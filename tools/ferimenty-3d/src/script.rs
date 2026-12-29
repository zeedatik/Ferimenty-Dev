#[derive(serde::Deserialize)]
#[serde(rename_all = "lowercase")]
enum VoiceRole {
    Narration,
    Dialogue,
}
// Deterministic two-actor blocking. Each beat stores its own incoming state.
pub(crate) mod acting;
pub(crate) mod avenue;
pub(crate) mod cinema;
pub(crate) mod framing;
pub(crate) mod rig;
use crate::{
    scene::{
        Shape::{self, *},
        Solid, ease, rgb,
    },
    story::Camera,
};
use glam::{Quat as Q, Vec3 as V};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::f32::consts::{PI, TAU};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    #[serde(default)]
    meshes: Vec<crate::mesh::Input>,
    actions: Option<Vec<String>>,
    voice_role: Option<VoiceRole>,
    #[serde(default)]
    effects: crate::surface::Effects,
    #[serde(default)]
    lighting: crate::lighting::Lighting,
    speech: Option<acting::Speech>,
    design: Option<crate::design::Input>,
    v: u8,
    cast: [String; 2],
    beats: Vec<String>,
    shot: Option<usize>,
}
#[derive(Clone, Copy, Debug, Serialize, PartialEq)]
#[serde(rename_all = "snake_case")]
enum Action {
    Walk,
    Give,
    Wave,
    Nod,
    Jump,
    Fly,
    HighFive,
    Listen,
}
#[derive(Clone, Copy, Serialize)]
struct Beat {
    actor: usize,
    action: Action,
    owner: Option<usize>,
    start: [f32; 2],
    end: [f32; 2],
}
pub struct Script {
    pub(crate) meshes: Vec<crate::mesh::Mesh>,
    pub(crate) effects: crate::surface::Effects,
    pub(crate) lighting: crate::lighting::Lighting,
    speech: Option<acting::Speech>,
    design: Option<std::boxed::Box<crate::design::Design>>,
    cast: [String; 2],
    beats: Vec<Beat>,
    shot: Option<usize>,
    night: bool,
    pub(crate) forest: bool,
    prop: Option<Shape>,
    color: V,
}
fn words(s: &str) -> String {
    s.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}
fn has(s: &str, options: &[&str]) -> bool {
    s.split_whitespace().any(|w| options.contains(&w))
}
fn side(i: usize) -> f32 {
    if i == 0 { -1. } else { 1. }
}
impl Script {
    pub fn parse(data: &[u8]) -> Result<Self, String> {
        let mut input: Input = serde_json::from_slice(data).map_err(|e| e.to_string())?;
        match input.voice_role {
            Some(VoiceRole::Narration) => input.speech = None,
            Some(VoiceRole::Dialogue)
                if input.speech.as_ref().and_then(|s| s.speaker).is_none() =>
            {
                return Err("dialogue requiere speech.speaker".into());
            }
            _ => {}
        }
        if let Some(actions) = input.actions {
            if actions.len() != input.beats.len() {
                return Err("actions requiere una indicación por frase".into());
            }
            for (line, cue) in input.beats.iter_mut().zip(actions) {
                if !cue.trim().is_empty() {
                    *line = cue;
                }
            }
        }
        if input
            .speech
            .as_ref()
            .is_some_and(|v| !v.valid() || (input.shot.is_none() && input.beats.len() != 1))
        {
            return Err(
                "speech: indicar shot, speaker 0/1, 1..2400 muestras y phones IPA ordenados en ms sin solapamiento".into(),
            );
        }
        let names = input.cast.each_ref().map(|s| words(s));
        if input.v != 3
            || names[0] == names[1]
            || names.iter().any(String::is_empty)
            || !(1..=128).contains(&input.beats.len())
            || input.shot.is_some_and(|i| i >= input.beats.len())
            || input.beats.iter().any(|s| s.trim().is_empty())
        {
            return Err("v3: dos nombres distintos, 1..128 frases y shot desde 0".into());
        }
        let all = words(&input.beats.join(" "));
        let prop = if has(&all, &["pelota", "balón", "bola", "ball"]) {
            Some(Ball)
        } else if has(&all, &["regalo", "paquete", "caja", "gift", "box"]) {
            Some(Rounded)
        } else if has(&all, &["aro", "anillo", "ring"]) {
            Some(Torus)
        } else {
            None
        };
        let prop_line = input
            .beats
            .iter()
            .map(|b| words(b))
            .find(|s| {
                has(
                    s,
                    &[
                        "pelota", "balón", "bola", "ball", "regalo", "paquete", "caja", "gift",
                        "box", "aro", "anillo", "ring",
                    ],
                )
            })
            .unwrap_or_default();
        let color = rgb(if has(&prop_line, &["rojo", "roja", "red"]) {
            "#fa4051"
        } else if has(&prop_line, &["azul", "blue"]) {
            "#3385fe"
        } else if has(
            &prop_line,
            &[
                "amarillo", "amarilla", "dorado", "dorada", "yellow", "golden",
            ],
        ) {
            "#ffbf29"
        } else {
            "#fa4051"
        })?;
        let mut design = input
            .design
            .map(|d| d.build(input.beats.len(), prop).map(std::boxed::Box::new))
            .transpose()?;
        let mut rigs = [0, 1].map(|i| design.as_ref().and_then(|d| d.actors[i].anatomy));
        let cinema = design.as_ref().is_some_and(|d| d.route.is_some());
        let mut beats: Vec<Beat> = Vec::new();
        let mut actor = 0;
        let mut owner = None;
        let home = [0, 1].map(|i| side(i) * rigs[i].map_or(0.91, |r| r.home()));
        let mut pos = home;
        let mut placed = [false; 2];
        for text in &input.beats {
            let s = format!(" {} ", words(text));
            let found = names
                .iter()
                .enumerate()
                .filter_map(|(i, n)| s.find(&format!(" {n} ")).map(|k| (k, i)))
                .min()
                .map(|(_, i)| i);
            actor = found.unwrap_or(actor);
            let neg = has(&s, &["no", "nunca", "never", "not"]);
            if !neg
                && found.is_some()
                && let Some(d) = design.as_mut()
            {
                let a = &mut d.actors[actor];
                if let Some((_, suffix)) = s.split_once(" alas ") {
                    let tint = match suffix.split_whitespace().next() {
                        Some("turquesa" | "turquesas") => Some("#24daca"),
                        Some("rojas") => Some("#f24a55"),
                        Some("verdes") => Some("#52c76f"),
                        Some("azules") => Some("#348def"),
                        Some("doradas") => Some("#ffc02a"),
                        Some("blancas") => Some("#fffcf2"),
                        Some("violetas") => Some("#9860eb"),
                        _ => None,
                    };
                    if let Some(tint) = tint {
                        a.wing_color = Some(tint.to_owned());
                    }
                }
            }
            let mut action = if neg {
                Action::Listen
            } else if has(
                &s,
                &[
                    "entrega",
                    "entregar",
                    "entregando",
                    "devolver",
                    "entregó",
                    "dio",
                    "da",
                    "devuelve",
                    "devolvió",
                    "pasó",
                    "pasa",
                    "gives",
                    "gave",
                    "hands",
                    "returns",
                ],
            ) {
                Action::Give
            } else if has(
                &s,
                &[
                    "camina",
                    "caminar",
                    "caminando",
                    "andar",
                    "avanza",
                    "caminó",
                    "acercó",
                    "acerca",
                    "avanzó",
                    "walks",
                    "walked",
                    "approaches",
                ],
            ) {
                Action::Walk
            } else if s.contains(" los cinco ") || s.contains(" high five ") {
                Action::HighFive
            } else if has(
                &s,
                &[
                    "saludó",
                    "saludar",
                    "saludando",
                    "saluda",
                    "despidió",
                    "waves",
                    "waved",
                ],
            ) {
                Action::Wave
            } else if has(
                &s,
                &[
                    "vuela",
                    "volar",
                    "volando",
                    "voló",
                    "revolotea",
                    "despegó",
                    "flies",
                    "flew",
                ],
            ) {
                Action::Fly
            } else if has(
                &s,
                &[
                    "saltó", "saltar", "saltando", "salta", "brincó", "jumps", "jumped",
                ],
            ) {
                Action::Jump
            } else if has(
                &s,
                &[
                    "asintió",
                    "asentir",
                    "asiente",
                    "asiente",
                    "agradeció",
                    "nodded",
                    "nods",
                ],
            ) {
                Action::Nod
            } else {
                Action::Listen
            };
            if action == Action::Fly {
                // Resolve missing wings once for the entire history, including earlier shots.
                if let Some(rig) = rigs[actor].as_mut() {
                    rig.prepare_flight();
                    if let Some(d) = design.as_mut() {
                        d.actors[actor].anatomy = Some(*rig);
                    }
                }
                if !rigs[actor].is_some_and(|r| r.can_fly()) {
                    action = Action::Listen;
                }
            }
            if owner.is_none()
                && prop.is_some()
                && (action == Action::Give
                    || has(
                        &s,
                        &[
                            "pelota", "balón", "bola", "ball", "regalo", "paquete", "caja", "gift",
                            "box", "aro", "anillo", "ring",
                        ],
                    ))
            {
                owner = Some(actor)
            }
            if action == Action::Give {
                if let Some(holder) = owner {
                    if found.is_some() && holder != actor {
                        action = Action::Listen
                    } else {
                        actor = holder
                    }
                } else {
                    action = Action::Listen
                }
            }
            if action == Action::HighFive && owner.is_some() {
                action = Action::Wave
            }
            if cinema && action == Action::Walk {
                action = Action::Listen;
            }
            if !placed[actor] && action == Action::Walk {
                pos[actor] = side(actor) * rigs[actor].map_or(1.75, |r| r.start());
                for b in &mut beats {
                    b.start[actor] = pos[actor];
                    b.end[actor] = pos[actor]
                }
            }
            let start = pos;
            if action == Action::Walk {
                pos[actor] = if pos[actor].abs() > home[actor].abs() {
                    home[actor]
                } else {
                    home[actor] * 0.92
                };
            }
            placed[actor] = true;
            if matches!(action, Action::Give | Action::HighFive) {
                placed = [true; 2]
            }
            beats.push(Beat {
                actor,
                action,
                owner,
                start,
                end: pos,
            });
            if action == Action::Give {
                owner = Some(1 - actor)
            }
        }
        if let Some(route) = design.as_mut().and_then(|d| d.route.as_mut()) {
            route.block_contacts(&beats);
        }
        let mut meshes = crate::mesh::compile(input.meshes)?;
        if !meshes.is_empty() && input.shot.is_none() && beats.len() > 1 {
            return Err("meshes v3 requiere shot para varios beats".into());
        }
        let mut script = Self {
            meshes: vec![],
            design,
            effects: input.effects.validate()?,
            lighting: input.lighting,
            speech: input.speech,
            cast: input.cast,
            beats,
            shot: input.shot,
            night: has(&all, &["noche", "luna", "night", "moon"]),
            forest: has(&all, &["bosque", "árboles", "forest", "woods"]),
            prop,
            color,
        };
        crate::mesh::bake_actors(&mut meshes, |t| {
            script.pose_parts(script.shot.unwrap_or(0), t, false, false)
        });
        script.meshes = meshes;
        Ok(script)
    }
    pub fn plan(&self) -> serde_json::Value {
        json!({"route":self.route().map(|r|&r.legs),"anatomy":self.design.as_ref().map(|d|d.actors.each_ref().map(|a|a.anatomy)),"sets":self.design.as_ref().map(|d|d.starts()),"cast":self.cast,"beats":self.beats,"night":self.night,"forest":self.forest})
    }
    fn route(&self) -> Option<&cinema::Route> {
        self.design.as_ref()?.route.as_ref()
    }
    pub(crate) fn timed_voice(&self) -> bool {
        self.speech.as_ref().is_some_and(|s| s.timed())
    }
    pub(crate) fn mesh_shot(&self, i: usize) -> bool {
        self.shot.unwrap_or(0) == i
    }
    pub(crate) fn index(&self, t: f32) -> (usize, f32) {
        if let Some(i) = self.shot {
            return (i, t);
        }
        let x = t * self.beats.len() as f32;
        let i = (x as usize).min(self.beats.len() - 1);
        (i, x - i as f32)
    }
    pub(crate) fn transition(&self, i: usize) -> Option<cinema::Transition> {
        self.route().map(|r| r.legs[i].transition())
    }
    pub(crate) fn road(&self, i: usize) -> Option<cinema::Road> {
        self.route().map(|r| r.road(i))
    }
    pub(crate) fn view_at(&self, i: usize, u: f32) -> (Camera, V, Option<V>) {
        let b = self.beats[i];
        let set = self.design.as_ref().map(|d| d.set(i));
        // Never override a directed route or hide an interaction to frame a speaker.
        if self.route().is_none()
            && self.shot.unwrap_or(0) == i
            && matches!(b.action, Action::Wave | Action::Listen | Action::Nod)
            && let Some(track) = self.speech.as_ref()
            && track.curve.len() >= 48
            && track.curve.iter().any(|v| v[0] > 8)
        {
            let actor = track.speaker.unwrap_or(b.actor);
            let head = |j: usize| {
                self.design
                    .as_ref()
                    .and_then(|d| d.actors[j].anatomy)
                    .map_or_else(
                        || body(b, j, u) + V::Y * 0.73,
                        |a| rig::Pose::new(a, b, j, u).portrait(),
                    )
            };
            let focus = head(actor);
            let other = head(1 - actor);
            let target = focus.lerp(other, 0.37) - V::Y * 0.125;
            // Leave room for the listener and for the 4.85-unit narrowest field of view.
            let limit = 2.425 / ((target.x - other.x).abs() + 0.58);
            let cam = Camera {
                target,
                fit: None,
                zoom: (1.40 + 0.20 * ease(u)).min(limit),
                yaw: side(actor) * (5. + 3. * ease(u)),
            };
            return (
                cam,
                set.map_or_else(
                    || rgb(if self.night { "#25244e" } else { "#7ed8ed" }).unwrap(),
                    |s| s.sky,
                ),
                Some(set.map_or_else(
                    || rgb(if self.night { "#385376" } else { "#89c66c" }).unwrap(),
                    |s| s.ground,
                )),
            );
        }
        if let (Some(r), Some(s)) = (self.route(), set) {
            return (r.legs[i].camera(u), s.sky, Some(s.ground));
        }
        let zoom: f32 = if matches!(b.action, Action::Give | Action::HighFive) {
            1.16
        } else {
            1.
        };
        let zoom = if self
            .design
            .as_ref()
            .is_some_and(|d| d.actors.iter().any(|a| a.anatomy.is_some()))
        {
            if b.action == Action::Fly {
                0.84
            } else if b.action == Action::Walk {
                0.93
            } else {
                zoom.min(1.04_f32)
            }
        } else {
            zoom
        };
        let (sky, grass) = if self.night {
            ("#25244e", "#385376")
        } else {
            ("#7ed8ed", "#89c66c")
        };
        (
            Camera {
                target: V::new(0., 0.06, 0.),
                fit: None,
                zoom,
                yaw: 0.,
            },
            set.map_or_else(|| rgb(sky).unwrap(), |s| s.sky),
            Some(set.map_or_else(|| rgb(grass).unwrap(), |s| s.ground)),
        )
    }
    pub fn pose(&self, t: f32) -> Vec<Solid> {
        let (i, u) = self.index(t);
        self.pose_at(i, u)
    }
    pub(crate) fn pose_at(&self, index: usize, u: f32) -> Vec<Solid> {
        self.pose_parts(index, u, true, true)
    }
    fn pose_parts(&self, index: usize, u: f32, scenery: bool, prop: bool) -> Vec<Solid> {
        let b = self.beats[index];
        let route = self.route();
        let travel = route.map(|r| r.legs[index].travel(u)).unwrap_or_default();
        let v = V::new;
        let mut stage = Stage(Vec::with_capacity(100));
        let id = Q::IDENTITY;
        let cream = "#fff2cd";
        let ink = "#222542";
        if scenery {
            if let Some(set) = self.design.as_ref().map(|d| d.set(index)) {
                stage.0.extend_from_slice(&set.scenery)
            } else {
                let leaf = if self.night { "#246072" } else { "#469f72" };
                for (i, x) in [-2.5, -1., 0.8, 2.5].into_iter().enumerate() {
                    stage.add(
                        Ball,
                        v(x, -1.26, -3.1),
                        v(1.45, 0.86 + 0.12 * (i % 2) as f32, 0.75),
                        id,
                        leaf,
                    );
                }
                if self.forest {
                    for (i, x) in [-2.27, -1.76, 1.79, 2.37].into_iter().enumerate() {
                        stage.add(
                            Cylinder,
                            v(x, -0.44, -1.6),
                            v(0.095, 0.7, 0.095),
                            id,
                            "#864a46",
                        );
                        let y = 0.13 + (i % 2) as f32 * 0.27;
                        stage.add(
                            Ball,
                            v(x, y, -1.6),
                            v(0.48, 0.74, 0.44),
                            id,
                            if self.night { "#234962" } else { "#247e68" },
                        );
                        for dx in [-0.21, 0.18] {
                            stage.ball(v(x + dx, y + dx, -1.2), 0.068, "#ffb947")
                        }
                    }
                }
                if self.night {
                    for i in 0..18 {
                        stage.ball(
                            v(
                                (i * 37 % 71) as f32 / 14. - 2.5,
                                (i * 13 % 23) as f32 / 23. - 0.1,
                                -2.8,
                            ),
                            0.017,
                            cream,
                        )
                    }
                }
                stage.ball(
                    v(0., 0.61, -2.7),
                    0.218,
                    if self.night { cream } else { "#ffdc66" },
                );
                for i in 0..7 {
                    let x = if i % 2 == 0 { 1. } else { -1. } * (2.17 + 0.21 * (i / 2) as f32);
                    stage.add(Ball, v(x, -0.99, 0.74), v(0.25, 0.21, 0.21), id, leaf);
                    stage.ball(
                        v(x, -0.8, 0.8),
                        0.057,
                        if i % 2 == 0 { "#ff8291" } else { cream },
                    );
                }
            }
        }
        let bodies = [body(b, 0, u), body(b, 1, u)];
        let pulse = (PI * u).sin().powi(2);
        let poses = [0, 1].map(|i| {
            self.design
                .as_ref()
                .and_then(|d| d.actors[i].anatomy)
                .map(|r| {
                    rig::Pose::new(r, route.map_or(b, |r| r.legs[index].acting(b, i)), i, u)
                        .travel(travel)
                })
        });
        let object = b.owner.map(|holder| {
            let held = |i: usize| {
                poses[i]
                    .as_ref()
                    .map_or(bodies[i] + v(-side(i) * 0.5, 0.06, 0.48), |p| {
                        p.world(p.grip())
                    })
            };
            if b.action == Action::Give {
                let f = ease((u - 0.14) / 0.72);
                held(holder).lerp(held(1 - holder), f)
                    + V::Y * (0.16 * (PI * f).sin().powi(2) - 0.034 * (TAU * f).sin().powi(2))
            } else {
                held(holder)
            }
        });
        for (i, base) in bodies.into_iter().enumerate() {
            let expr = self.expression(index, i, u);
            let sign = side(i);
            let active = b.actor == i;
            let fur = if i == 0 { "#e87839" } else { "#7c78d4" };
            let shirt = if i == 0 { "#187d8e" } else { "#eaaa31" };
            let actor = self.design.as_ref().map(|d| &d.actors[i]);
            if let (Some(p), Some(a)) = (&poses[i], actor) {
                let start = stage.0.len();
                let local = object.map(|c| p.local(c));
                p.draw(&mut stage, a, local, expr);
                if let Some(r) = route {
                    p.detail(&mut stage, a, local, r.looks[i]);
                    p.place(&mut stage.0[start..]);
                    for part in &mut stage.0[start..] {
                        part.style = r.styles[i];
                    }
                }
                continue;
            }
            let (fur, shirt) = actor.map_or((fur, shirt), |a| (a.skin.as_str(), a.suit.as_str()));
            let walk = active && b.action == Action::Walk;
            let sway = if walk { (TAU * 2. * u).sin() } else { 0. };
            let nod = if active && b.action == Action::Nod {
                0.29 * (TAU * u).sin() * pulse
            } else {
                0.
            };
            let tilt = if b.action == Action::Give {
                0.19 * pulse
            } else {
                0.
            };
            let face = Q::from_rotation_y(-sign * (0.4 + tilt))
                * Q::from_rotation_x(nod + tilt + expr.tilt)
                * Q::from_rotation_z(sway * 0.08);
            let head = base + v(0., 0.73, 0.);
            for j in 0..2 {
                let a = side(j);
                let hip = base + v(a * 0.16, -0.225, 0.);
                // The support foot stays fixed while the other crosses half a stride.
                let foot = foot_position(b, i, j, u, base);
                stage.limb(hip, foot, 0.079, ink);
                stage.add(Ball, foot, v(0.152, 0.103, 0.185), id, ink);
                if actor.is_none() {
                    let ear = head + face * v(a * 0.281, 0.33, 0.);
                    let rot = face * Q::from_rotation_z(-a * (0.33 + 0.08 * sway));
                    let h = if i == 0 { 0.19 } else { 0.295 };
                    stage.add(Ball, ear, v(0.134, h, 0.119), rot, fur);
                    stage.add(
                        Ball,
                        ear + face * V::Z * 0.055,
                        v(0.082, h * 0.78, 0.079),
                        rot,
                        "#ffadb1",
                    );
                }
                let blink = 1. - 0.93 * (1. - ((u - 0.32 - 0.3 * i as f32) / 0.045).abs()).max(0.);
                let eye = head + face * v(a * 0.177 + expr.gaze, 0.02, 0.386);
                stage.add(Ball, eye, v(0.046, 0.073 * blink, 0.036), face, ink);
                stage.add(
                    Ball,
                    head + face * v(a * 0.17, 0.134 + expr.lift, 0.357),
                    v(0.07, 0.015, 0.021),
                    face * Q::from_rotation_y(a * 0.46) * Q::from_rotation_z(-a * 0.14),
                    ink,
                );
                if blink > 0.6 {
                    stage.ball(eye + face * v(-0.012, 0.025, 0.033), 0.013, cream)
                }
                stage.add(
                    Ball,
                    head + face * v(a * 0.252, -0.06, 0.357),
                    v(0.06, 0.024, 0.023),
                    face,
                    "#ff907d",
                );
            }
            stage.add(
                actor.map_or(Ball, |a| a.body),
                base,
                v(0.334, 0.383, 0.287),
                id,
                shirt,
            );
            if let Some(a) = actor {
                a.attach(&mut stage.0, head, face, base)
            } else {
                stage.add(Torus, base + V::Y * 0.304, v(0.363, 0.29, 0.35), id, cream);
            }
            stage.add(
                actor.map_or(Ball, |a| a.head),
                head,
                v(0.489, 0.424, if actor.is_some() { 0.34 } else { 0.4 }),
                face,
                fur,
            );
            stage.add(
                Ball,
                head + face * v(0., -0.045, 0.197),
                v(0.407, 0.323, 0.225),
                face,
                cream,
            );
            stage.add(
                Ball,
                head + face * v(0., -0.066, 0.42),
                v(0.052, 0.034, 0.023),
                face,
                ink,
            );
            expr.mouth(&mut stage, head + face * v(0., -0.14, 0.419), face, 1.13);
            for outer in [false, true] {
                let dir = if outer { sign } else { -sign };
                let shoulder = base + v(dir * 0.266, 0.156, 0.045);
                let mut hand = base + v(dir * 0.38, -0.205, 0.16 + sway * dir * 0.119);
                if outer && active && b.action == Action::Wave {
                    let raise = ease(u.min(1. - u) / 0.24);
                    let angle = 2.54 + 0.42 * (TAU * 3. * u).sin() * pulse;
                    let lifted = shoulder + v(dir * 0.44 * angle.sin(), -0.44 * angle.cos(), 0.16);
                    hand = hand.lerp(lifted, raise) + V::X * dir * (0.19 * (PI * raise).sin());
                }
                if !outer {
                    if let Some(center) = object {
                        let reach = if b.action != Action::Give {
                            if b.owner == Some(i) { 1. } else { 0. }
                        } else if active {
                            1. - ease((u - 0.55) / 0.28)
                        } else {
                            ease((u - 0.17) / 0.28)
                        };
                        hand = hand.lerp(center + v(sign * 0.242, -0.042, 0.), reach);
                    } else if b.action == Action::HighFive {
                        hand = hand.lerp(v(sign * 0.095, 0.14, 0.36), ease(u.min(1. - u) / 0.42));
                    }
                }
                // Solve the two arm segments in the plane defined by the elbow guide.
                let delta = hand - shoulder;
                let guide = v(dir * 0.52, -1., -0.22);
                let axis = delta.normalize_or_zero();
                let bend = (guide - axis * guide.dot(axis)).normalize_or_zero();
                let flex = (0.305_f32.powi(2) - delta.length_squared() * 0.25)
                    .max(0.)
                    .sqrt();
                let elbow = (shoulder + hand) * 0.5 + bend * flex;
                stage.limb(shoulder, elbow, 0.091, shirt);
                stage.limb(elbow, hand, 0.084, fur);
                stage.ball(hand, 0.103, cream);
            }
        }
        if prop && let (Some(center), Some(shape)) = (object, self.prop) {
            stage.0.push(Solid {
                style: Default::default(),
                center,
                shape,
                size: V::splat(0.174),
                rot: if matches!(shape, Torus) {
                    Q::from_rotation_x(PI / 2.)
                } else {
                    id
                },
                color: self.color,
            });
            if matches!(shape, Rounded) {
                stage.add(Box, center, v(0.029, 0.177, 0.177), id, "#ffdb60")
            }
        }
        stage.0
    }
}
fn foot_position(b: Beat, i: usize, j: usize, u: f32, base: V) -> V {
    let mut foot = V::new(base.x + side(j) * 0.16, -0.95, 0.06);
    if b.actor == i && b.action == Action::Walk {
        let first = if i == j { 0 } else { 1 };
        let mut fraction = 0.;
        for step in [first, first + 2] {
            let phase = (4. * u - step as f32).clamp(0., 1.);
            fraction += 0.5 * ease(phase);
            foot.y += 0.105 * (PI * phase).sin();
        }
        foot.x = b.start[i] + (b.end[i] - b.start[i]) * fraction + side(j) * 0.16;
    } else if b.actor == i && b.action == Action::Jump {
        foot.y += (base.y + 0.49).max(0.);
    }
    foot
}
fn body(b: Beat, i: usize, u: f32) -> V {
    let mut y = -0.49 + 0.022 * (PI * u).sin().powi(2);
    if i == b.actor {
        match b.action {
            Action::Walk => y += 0.042 * (TAU * 2. * u).sin().powi(2),
            Action::Jump => {
                let f = ((u - 0.2) / 0.6).clamp(0., 1.);
                // Bend before takeoff, then absorb impact without sinking the planted feet.
                let load = (PI * (u / 0.2).clamp(0., 1.)).sin().powi(2);
                let land = (PI * ((u - 0.8) / 0.2).clamp(0., 1.)).sin().powi(2);
                y += 1.36 * f * (1. - f) - 0.085 * load - 0.062 * land
            }
            _ => (),
        }
    }
    V::new(b.start[i] + (b.end[i] - b.start[i]) * ease(u), y, 0.)
}
struct Stage(Vec<Solid>);
impl Stage {
    fn add(&mut self, shape: Shape, center: V, size: V, rot: Q, c: &str) {
        self.0.push(Solid {
            style: Default::default(),
            shape,
            center,
            size,
            rot,
            color: rgb(c).unwrap(),
        })
    }
    fn ball(&mut self, p: V, r: f32, c: &str) {
        self.add(Ball, p, V::splat(r), Q::IDENTITY, c)
    }
    fn limb(&mut self, a: V, b: V, r: f32, c: &str) {
        let d = b - a;
        self.add(
            Capsule,
            (a + b) * 0.5,
            V::new(r / 0.45, d.length() * 0.5 + r, r / 0.45),
            Q::from_rotation_arc(V::Y, d.normalize_or_zero()),
            c,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const SAMPLE: &[u8] = include_bytes!("../examples/script.json");
    #[test]
    fn pass_and_return_keep_contact() {
        let mut s = Script::parse(SAMPLE).unwrap();
        assert_eq!(
            s.beats.iter().map(|b| b.owner.unwrap()).collect::<Vec<_>>(),
            [0, 0, 0, 1, 1, 0]
        );
        for shot in [2, 4] {
            s.shot = Some(shot);
            for i in 0..=100 {
                let solids = s.pose(i as f32 / 100.);
                let ball = solids.last().unwrap();
                let touching = solids
                    .iter()
                    .filter(|p| {
                        p.size == V::splat(0.103) && p.center.distance(ball.center) <= 0.277
                    })
                    .count();
                assert!(touching >= 1);
                if i == 50 {
                    assert_eq!(touching, 2)
                }
            }
            let at_end = s.pose(1.);
            s.shot = Some(shot + 1);
            let next = s.pose(0.);
            for (a, b) in at_end.iter().zip(next) {
                assert!(
                    a.center.distance(b.center) < 0.0001,
                    "{:?} {:?}",
                    a.center,
                    b.center
                )
            }
        }
    }
    #[test]
    fn stance_does_not_slide() {
        let s = Script::parse(SAMPLE).unwrap();
        let b = s.beats[0];
        let feet = |t| [0, 1].map(|j| foot_position(b, 0, j, t, body(b, 0, t)));
        let mut prev = feet(0.);
        for i in 1..=100 {
            let next = feet(i as f32 / 100.);
            assert!(
                (0..2).any(
                    |j| (next[j].y + 0.95).abs() < 0.0001 && next[j].distance(prev[j]) < 0.0001
                )
            );
            prev = next;
        }
    }
    #[test]
    fn high_five_and_negation() {
        let mut s=Script::parse(r#"{"v":3,"cast":["Ana","Sol"],"beats":["Ana y Sol chocan los cinco de noche","Sol no salta"]}"#.as_bytes()).unwrap();
        assert!(s.night);
        assert_eq!(s.beats[1].action, Action::Listen);
        s.shot = Some(0);
        let pose = s.pose(0.5);
        let hands: Vec<_> = pose
            .iter()
            .filter(|p| p.size == V::splat(0.103) && p.center.x.abs() < 0.2)
            .collect();
        assert_eq!(hands.len(), 2);
        assert!(hands[0].center.distance(hands[1].center) < 0.206);
    }
}

#[cfg(test)]
mod quality;
