//! Motor `animated_html` (contrato v11): presets de movimiento derivados de la `SceneSpec` y el
//! runtime JavaScript que los evalúa como función pura del tiempo.
//!
//! No toca el compilador de escenas: parte del HTML estático que ya produce `compile_to_html` y le
//! añade, antes de `</body>`, la configuración y el runtime. El navegador fija `t` con
//! `window.__setTime(t)` fotograma a fotograma (seek determinista). Contrato en
//! `docs/contratos/CAMBIO-11.md`.

use ferimenty_domain::logic::csp;
use ferimenty_domain::{CameraMove, SceneSpec, Template, VisualAction};
use ferimenty_domain::{MotionKey, MotionTrack, Movement, TrackEase};
use std::fmt::Write;

/// Versión del runtime y de los presets; entra en la clave de caché de los clips.
pub const MOTION_VERSION: &str = "motion/11";

/// Runtime embebido (sin red, `Date.now`, `Math.random` ni capas del compositor).
pub const RUNTIME_JS: &str = include_str!("motion_runtime.js");

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Entrance {
    /// Todo está en su sitio desde el primer fotograma (el movimiento lo ponen las pistas de la IA).
    None,
    Rise,
    Pop,
    Fade,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Emphasis {
    Pop,
    Breathe,
    Hop,
    None,
}

impl Entrance {
    fn name(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Rise => "rise",
            Self::Pop => "pop",
            Self::Fade => "fade",
        }
    }
}

impl Emphasis {
    fn name(self) -> &'static str {
        match self {
            Self::Pop => "pop",
            Self::Breathe => "breathe",
            Self::Hop => "hop",
            Self::None => "none",
        }
    }
}

/// Movimiento acotado de una escena: solo valores de enums cerrados y números.
#[derive(Clone, PartialEq, Debug)]
pub struct MotionPlan {
    /// Aceleración: cada instante `t` del video muestra el `t * pace` de la animación.
    pub pace: f32,
    pub(crate) cut: Option<serde_json::Value>,
    pub(crate) voice: Option<serde_json::Value>,
    pub rig: Option<serde_json::Value>,
    pub entrance: Entrance,
    pub emphasis: Emphasis,
    /// Selector CSS dentro del SVG de arte; `None` si el héroe es el título.
    pub hero_selector: Option<String>,
    pub camera: CameraMove,
    pub camera_amount: u8,
    pub focus: (f32, f32),
    pub duration_s: f32,
    /// Pistas de movimiento que la IA le puso a las piezas de su dibujo (`SceneSpec.art.motion`).
    pub tracks: Vec<ferimenty_domain::MotionTrack>,
    /// Trayectoria de la cosa protagonista; se calcula sobre su sitio en la página.
    pub movement: Option<Movement>,
    /// Movimiento ya terminado en la toma anterior: la cosa empieza y se queda donde acabó.
    pub settled: Option<Movement>,
    /// Segunda acción, encadenada tras `movement`.
    pub then: Option<Movement>,
    /// Humo, vapor, polvo o fuego: brotan y suben, nunca caen ni rebotan.
    pub airy: bool,
    /// Hay una criatura que mira lo que pasa.
    pub watcher: bool,
    /// El recorrido termina junto a la otra cosa («hasta la cama»).
    pub until: bool,
    /// Lo que va dentro se mueve con su recipiente.
    pub carried: bool,
    /// Acciones con papeles ya repartidas (`MotionPlan::act`).
    pub(crate) acting: Option<serde_json::Value>,
}

fn ident(s: &str) -> String {
    let t: String = s
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' {
                c
            } else {
                '-'
            }
        })
        .collect();
    if t.is_empty() { "s".into() } else { t }
}

fn camera_name(m: CameraMove) -> &'static str {
    match m {
        CameraMove::None => "none",
        CameraMove::PushIn => "push-in",
        CameraMove::PullOut => "pull-out",
        CameraMove::PanLeft => "pan-left",
        CameraMove::PanRight => "pan-right",
        CameraMove::DriftUp => "drift-up",
        CameraMove::DriftDown => "drift-down",
        CameraMove::ShakeSoft => "shake-soft",
    }
}

/// Deriva el movimiento de la spec: entrada por plantilla, énfasis por la pose del héroe, cámara y
/// foco de la propia spec. Determinista: la misma spec y duración dan el mismo plan.
///
/// `action` (la `visual_action` de la dirección, contrato v10) afina la entrada según la forma de la
/// información: una cita o un capítulo entran con fundido y un número, con rebote.
pub fn motion_for_spec(
    spec: &SceneSpec,
    duration_s: f32,
    action: Option<&VisualAction>,
) -> MotionPlan {
    let entrance = match action.and_then(|a| a.form.as_deref()) {
        Some("cita" | "capitulo") => Entrance::Fade,
        Some("numero") => Entrance::Pop,
        _ => match spec.template {
            Template::AlertScene | Template::PropFocus => Entrance::Pop,
            Template::QuoteCard | Template::ThoughtMemory | Template::CtaEnd => Entrance::Fade,
            _ => Entrance::Rise,
        },
    };
    // Un dibujo de la IA con movimiento propio manda: entra como ella dijo y las pistas hacen el resto.
    let (entrance, tracks) = match spec.art.as_ref().and_then(|a| a.motion.as_ref()) {
        Some(m) => (
            match m.entrance {
                ferimenty_domain::ArtEntrance::None => Entrance::None,
                ferimenty_domain::ArtEntrance::Fade => Entrance::Fade,
                ferimenty_domain::ArtEntrance::Rise => Entrance::Rise,
                ferimenty_domain::ArtEntrance::Pop => Entrance::Pop,
            },
            m.tracks.clone(),
        ),
        None => (entrance, Vec::new()),
    };
    let (hero_selector, emphasis) = match spec.hero.split_once('.') {
        Some(("cast", i)) => {
            let member = i.parse::<usize>().ok().and_then(|i| spec.cast.get(i));
            let emphasis = match member.map(|c| c.pose.as_str()) {
                Some("jump") => Emphasis::Hop,
                Some("slump" | "peek") => Emphasis::Breathe,
                _ => Emphasis::Pop,
            };
            (
                member.map(|c| format!("g.k-{}", ident(&c.id))),
                if member.is_some() {
                    emphasis
                } else {
                    Emphasis::None
                },
            )
        }
        Some(("props", i)) => {
            let prop = i.parse::<usize>().ok().and_then(|i| spec.props.get(i));
            match prop {
                Some(p) => (
                    Some(format!("use[href$=\"-p-{}\"]", ident(&p.id))),
                    Emphasis::Pop,
                ),
                None => (None, Emphasis::None),
            }
        }
        _ => (None, Emphasis::None),
    };
    // El arte externo trae su propio movimiento y las figuras, sus gestos.
    let movement = action
        .filter(|_| spec.art.is_none() && spec.hero.starts_with("props."))
        .and_then(|a| a.movement);
    MotionPlan {
        movement,
        airy: spec
            .hero
            .strip_prefix("props.")
            .and_then(|i| i.parse::<usize>().ok())
            .and_then(|i| spec.props.get(i))
            .is_some_and(|p| {
                [
                    "smoke", "humo", "fire", "fuego", "llama", "dust", "polvo", "steam", "vapor",
                    "dash",
                ]
                .iter()
                .any(|w| p.id.contains(w))
            }),
        then: spec.then_movement.filter(|_| movement.is_some()),
        settled: spec.settled.filter(|_| spec.hero.starts_with("props.")),
        watcher: spec
            .props
            .iter()
            .enumerate()
            .any(|(i, p)| spec.hero != format!("props.{i}") && p.id.starts_with("fm-")),
        until: spec
            .props
            .iter()
            .any(|p| p.faces.as_deref() == Some("stop")),
        carried: spec
            .props
            .iter()
            .any(|p| p.faces.as_deref() == Some("inside")),
        acting: None,
        pace: 1.0,
        cut: None,
        voice: None,
        rig: spec
            .art
            .as_ref()
            .and_then(|a| a.motion.as_ref())
            .and_then(|m| m.rig.clone()),
        entrance,
        emphasis,
        hero_selector,
        camera: spec.camera.movement,
        camera_amount: spec.camera.amount.clamp(1, 3),
        focus: spec.framing.as_ref().map_or((0.5, 0.5), |f| {
            (f.focus.x.clamp(0.0, 1.0), f.focus.y.clamp(0.0, 1.0))
        }),
        duration_s: duration_s.max(0.1),
        tracks,
    }
}

impl MotionPlan {
    fn config_json(&self) -> String {
        let mut s = String::new();
        let _ = write!(
            s,
            "{{\"duration\":{:.4},\"entrance\":\"{}\",\"emphasis\":\"{}\",\"hero_selector\":{},\
             \"camera\":{{\"move\":\"{}\",\"amount\":{}}},\"focus\":[{:.3},{:.3}],\"tracks\":{},\"cut\":{},\"voice\":{},\"rig\":{}}}",
            self.duration_s,
            self.entrance.name(),
            self.emphasis.name(),
            self.hero_selector
                .as_ref()
                .map_or_else(|| "null".to_string(), |h| format!("{h:?}")),
            camera_name(self.camera),
            self.camera_amount,
            self.focus.0,
            self.focus.1,
            serde_json::to_string(&self.tracks).unwrap_or_else(|_| "[]".into()),
            serde_json::to_string(&self.cut).unwrap_or_else(|_| "null".into()),
            serde_json::to_string(&self.voice).unwrap_or_else(|_| "null".into()),
            serde_json::to_string(&self.rig).unwrap_or_else(|_| "null".into())
        );
        s.replace('<', "\\u003c")
    }
}

/// Sitio de un objeto en el lienzo, leído de su `data-box`.
#[derive(Clone, Copy)]
struct Placed {
    x: f32,
    y: f32,
    size: f32,
    width: f32,
    height: f32,
}

impl Placed {
    fn read(html: &str, id: &str) -> Option<Self> {
        let (_, rest) = html.split_once(&format!("id=\"{id}\" data-box=\""))?;
        let mut values = rest.split('"').next()?.split(' ').map(str::parse::<f32>);
        let mut next = || values.next()?.ok();
        Some(Self {
            x: next()?,
            y: next()?,
            size: next()?,
            width: next()?,
            height: next()?,
        })
    }
}

fn key((t, x, y): (f32, f32, f32)) -> MotionKey {
    MotionKey {
        t,
        x,
        y,
        r: 0.0,
        s: 1.0,
        o: 1.0,
        d: None,
    }
}

fn track(target: &str, keys: Vec<MotionKey>) -> MotionTrack {
    MotionTrack {
        target: target.into(),
        keys,
        ease: TrackEase::Linear,
        repeat: 1,
        yoyo: false,
        pivot: None,
    }
}

/// Como `trajectory`, pero quien avanza hacia algo se detiene al tocarlo.
fn way(movement: Movement, hero: Placed, other: Option<Placed>, until: bool) -> Vec<MotionTrack> {
    match other {
        Some(other) if until && movement == Movement::Avanzar => {
            let side = if other.x < hero.x { -1.0 } else { 1.0 };
            let near = other.x - hero.x - side * (hero.size + other.size) * 0.46;
            // Sale del borde contrario a donde va.
            let from = if side > 0.0 {
                hero.size / 2.0 - hero.x
            } else {
                hero.width - hero.size / 2.0 - hero.x
            };
            let start = if side > 0.0 {
                from.min(near)
            } else {
                from.max(near)
            };
            let keys = [(0.05, start, 0.0), (0.75, near, 0.0)];
            let keys = keys.into_iter().map(key).collect();
            vec![track("ferimenty-hero", keys)]
        }
        _ => trajectory(movement, hero, other),
    }
}

/// Recorrido visible durante casi toda la toma y sin salir del lienzo.
fn trajectory(movement: Movement, hero: Placed, other: Option<Placed>) -> Vec<MotionTrack> {
    let half = hero.size / 2.0;
    let left = (hero.x - half).max(0.0);
    let right = (hero.width - hero.x - half).max(0.0);
    // Lo que sube no se mete bajo el título.
    let up = (hero.y - half - hero.height * 0.2).max(0.0);
    // Suelo: deja libre la franja de subtítulos.
    let floor = (hero.height * 0.82 - hero.y - half).max(0.0);
    let path = |points: &[(f32, f32, f32)]| points.iter().copied().map(key).collect::<Vec<_>>();
    let scaled = |from: f32, to: f32| {
        let mut keys = path(&[(0.05, 0.0, 0.0), (0.9, 0.0, 0.0)]);
        keys[0].s = from;
        keys[1].s = to;
        let mut t = track("ferimenty-hero", keys);
        t.pivot = Some([0.5, 1.0]);
        t
    };
    let turning = |from: f32, to: f32, repeat: u8, yoyo: bool, pivot: [f32; 2]| {
        let mut keys = path(&[(0.0, 0.0, 0.0), (1.0, 0.0, 0.0)]);
        keys[0].r = from;
        keys[1].r = to;
        let mut t = track("ferimenty-hero", keys);
        (t.repeat, t.yoyo, t.pivot) = (repeat, yoyo, Some(pivot));
        t
    };
    let moving = |points: &[(f32, f32, f32)]| track("ferimenty-hero", path(points));
    match movement {
        Movement::Caer => vec![moving(&[
            (0.1, 0.0, -up * 0.9),
            (0.65, 0.0, floor),
            (0.75, 0.0, floor - hero.height * 0.04),
            (0.85, 0.0, floor),
        ])],
        Movement::Rebotar => vec![moving(&[
            (0.05, 0.0, -up * 0.8),
            (0.25, 0.0, floor),
            (0.4, 0.0, -up * 0.4),
            (0.55, 0.0, floor),
            (0.68, 0.0, -up * 0.2),
            (0.8, 0.0, floor),
        ])],
        Movement::Avanzar => vec![moving(&[(0.05, -left * 0.9, 0.0), (0.9, right * 0.9, 0.0)])],
        Movement::Chocar => {
            if let Some(other) = other {
                let side = if other.x < hero.x { -1.0 } else { 1.0 };
                let gap = ((other.x - hero.x).abs() - (hero.size + other.size) / 2.0).max(0.0);
                // Los dos acaban a la misma altura para tocarse.
                let drop = other.y - hero.y;
                let back = hero.width * 0.08;
                // Acaban tocándose: el rebote es corto y vuelven al contacto.
                let reach = gap / 2.0 + hero.size.min(other.size) * 0.04;
                let meet = |sign: f32, dy: f32, target: &str| {
                    track(
                        target,
                        path(&[
                            (0.1, -sign * back, 0.0),
                            (0.55, sign * reach, dy),
                            (0.7, sign * (reach - back / 4.0), dy),
                            (0.85, sign * reach, dy),
                        ]),
                    )
                };
                let mut flash = track(
                    "ferimenty-flash",
                    path(&[(0.54, 0.0, 0.0), (0.56, 0.0, 0.0), (0.76, 0.0, 0.0)]),
                );
                (flash.keys[0].o, flash.keys[0].s) = (0.0, 0.5);
                flash.keys[1].s = 0.8;
                (flash.keys[2].o, flash.keys[2].s) = (0.0, 1.5);
                flash.pivot = Some([0.5, 0.5]);
                vec![
                    meet(side, drop / 2.0, "ferimenty-hero"),
                    meet(-side, -drop / 2.0, "ferimenty-other"),
                    flash,
                ]
            } else {
                vec![moving(&[
                    (0.1, -left * 0.8, 0.0),
                    (0.55, right, 0.0),
                    (0.72, right * 0.4, 0.0),
                    (0.85, right * 0.55, 0.0),
                ])]
            }
        }
        Movement::Alejarse => {
            let mut away = moving(&[(0.05, 0.0, 0.0), (0.9, right * 0.8, -up * 0.8)]);
            away.keys[1].s = 0.45;
            vec![away]
        }
        Movement::Encoger => vec![scaled(1.0, 0.35)],
        Movement::Crecer => {
            let fits = 2.0 * hero.x.min(hero.width - hero.x) / hero.size.max(1.0);
            vec![scaled(0.45, fits.clamp(1.0, 1.15))]
        }
        Movement::Derretir => {
            let mut melt = scaled(1.0, 0.65);
            melt.keys[0].t = 0.0;
            melt.keys[1].t = 1.0;
            let mut tracks = vec![melt];
            // Gotas que caen de forma continua, desfasadas.
            tracks.extend((0..DROPS).map(|i| {
                let start = f32::from(i) * 0.22;
                let mut fall = path(&[(start, 0.0, 0.0), (start + 0.3, 0.0, hero.size * 0.55)]);
                fall[1].o = 0.0;
                let mut t = track(&format!("ferimenty-drop-{i}"), fall);
                t.repeat = 3;
                t
            }));
            tracks
        }
        Movement::Sonar => {
            let mut tracks = vec![turning(-5.0, 5.0, 8, true, [0.5, 1.0])];
            tracks.extend((0..WAVES).map(|i| {
                let start = f32::from(i) * 0.2;
                let mut out = path(&[
                    (start, 0.0, 0.0),
                    (start + 0.4, hero.size * 0.25, -hero.size * 0.1),
                ]);
                (out[0].s, out[1].s, out[1].o) = (0.6, 1.4, 0.0);
                let mut t = track(&format!("ferimenty-wave-{i}"), out);
                t.repeat = 3;
                t
            }));
            tracks
        }
        Movement::Brillar => {
            let mut keys = path(&[(0.0, 0.0, 0.0), (1.0, 0.0, 0.0)]);
            (keys[0].s, keys[0].o, keys[1].s) = (0.85, 0.35, 1.15);
            let mut glow = track("ferimenty-glow", keys);
            (glow.repeat, glow.yoyo, glow.pivot) = (6, true, Some([0.5, 0.5]));
            vec![glow]
        }
        Movement::Desinflarse => {
            // Vueltas que se cierran mientras pierde aire, hasta caer al suelo.
            let radius = left.min(right).min(hero.width * 0.22);
            let lift = up.min(hero.height * 0.18);
            let points: Vec<(f32, f32, f32)> = (0..=12_u8)
                .map(|i| {
                    let k = f32::from(i) / 12.0;
                    let a = f32::from(i) * std::f32::consts::FRAC_PI_2;
                    let reach = 1.0 - k * 0.6;
                    (
                        0.05 + k * 0.75,
                        radius * reach * a.sin(),
                        -lift * reach * (1.0 - a.cos()) / 2.0,
                    )
                })
                .chain([(0.92, 0.0, floor)])
                .collect();
            let mut erratic = moving(&points);
            for (i, k) in erratic.keys.iter_mut().enumerate() {
                let i = i as f32;
                k.s = 1.0 - 0.05 * i;
                k.r = i * 90.0;
            }
            if let Some(last) = erratic.keys.last_mut() {
                last.r = 1080.0;
            }
            vec![erratic]
        }
        Movement::Empujar => {
            let toward = other.map_or(right * 0.8, |o| {
                let gap = ((o.x - hero.x).abs() - (hero.size + o.size) / 2.0).max(0.0);
                if o.x < hero.x { -gap } else { gap }
            });
            let back = -toward.signum() * hero.width * 0.08;
            vec![moving(&[
                (0.05, back, 0.0),
                (0.3, toward, 0.0),
                (0.45, back, 0.0),
                (0.68, toward, 0.0),
                (0.82, back, 0.0),
            ])]
        }
        Movement::Recoger | Movement::Encontrar => {
            let Some(other) = other else {
                let mut look =
                    moving(&[(0.1, 0.0, 0.0), (0.5, 0.0, floor * 0.5), (0.85, 0.0, 0.0)]);
                look.keys[1].s = 1.15;
                return vec![look];
            };
            let side = if other.x < hero.x { -1.0 } else { 1.0 };
            let gap = ((other.x - hero.x).abs() - (hero.size + other.size) / 2.0).max(0.0);
            // Llega hasta tocarlo y parte desde lejos, sin salir del lienzo.
            let near = side * (gap + hero.size.min(other.size) * 0.1);
            let away = if side < 0.0 { right } else { left };
            let start = -side * away.min(hero.width * 0.3);
            let arrive = moving(&[(0.05, start, 0.0), (0.55, near, 0.0)]);
            let mut keys = path(&[(0.55, 0.0, 0.0), (0.72, 0.0, 0.0), (0.9, 0.0, 0.0)]);
            if movement == Movement::Recoger {
                // Lo recogido se une a quien llega y desaparece en él.
                for k in &mut keys[1..] {
                    k.x = hero.x + near - other.x;
                    k.y = hero.y - other.y;
                    (k.s, k.o) = (0.2, 0.0);
                }
            } else {
                keys[1].s = 1.3;
            }
            let mut found = track("ferimenty-other", keys);
            found.pivot = Some([0.5, 0.5]);
            vec![arrive, found]
        }
        Movement::Girar => vec![turning(0.0, 360.0, 2, false, [0.5, 0.5])],
        Movement::Balancear => vec![turning(-8.0, 8.0, 4, true, [0.5, 1.0])],
    }
}

fn continues(movement: Movement) -> bool {
    matches!(movement, Movement::Alejarse | Movement::Encoger)
}

/// Sigue desde el estado final un poco más, sin llegar a perder la cosa de vista.
fn go_on(track: &mut MotionTrack) {
    if let Some(mut from) = track.keys.last().cloned() {
        from.t = 0.05;
        let mut to = from.clone();
        (to.t, to.x, to.y, to.s) = (0.9, from.x * 1.1, from.y * 1.1, from.s * 0.8);
        track.keys = vec![from, to];
    }
}

const DROPS: u8 = 4;
const WAVES: u8 = 3;

/// Piezas que acompañan a algunas acciones, en las coordenadas del lienzo y junto a la cosa.
fn effects(movement: Movement, hero: Placed, other: Option<Placed>) -> String {
    let (x, y, half) = (hero.x, hero.y, hero.size / 2.0);
    match movement {
        Movement::Derretir => (0..DROPS)
            .map(|i| {
                let dx = x + half * (f32::from(i) * 0.4 - 0.6);
                // Que se lea en el video aunque la cosa sea pequeña.
                let wide = (half * 0.11).max(hero.width * 0.016);
                format!(
                    r##"<ellipse id="ferimenty-drop-{i}" cx="{dx:.1}" cy="{:.1}" rx="{wide:.1}" ry="{:.1}" fill="#7cc8ee" stroke="#1f6f9f" stroke-width="{:.1}"/>"##,
                    y + half * 0.7,
                    wide * 1.6,
                    wide * 0.25
                )
            })
            .collect(),
        Movement::Sonar => (0..WAVES)
            .map(|i| {
                // Hacia el lado con más sitio.
                let side = if x > hero.width / 2.0 { -1.0 } else { 1.0 };
                let from = x + side * (half + half * 0.15 * f32::from(i));
                format!(
                    r##"<path id="ferimenty-wave-{i}" d="M{from:.1} {:.1}q{:.1} {:.1} 0 {:.1}" fill="none" stroke="var(--fg)" stroke-width="{:.1}" stroke-linecap="round"/>"##,
                    y - half * 0.5,
                    side * half * 0.25,
                    half * 0.25,
                    half * 0.5,
                    half * 0.05
                )
            })
            .collect(),
        Movement::Brillar => format!(
            r##"<circle id="ferimenty-glow" cx="{x:.1}" cy="{y:.1}" r="{:.1}" fill="#ffe27a" opacity=".55"/>"##,
            half * 1.25
        ),
        // Destello plano donde se tocan.
        Movement::Chocar => other.map_or_else(String::new, |other| {
            let (cx, cy) = ((x + other.x) / 2.0, (y + other.y) / 2.0);
            let r = hero.size.min(other.size) * 0.55;
            let points: Vec<String> = (0..16_u8)
                .map(|i| {
                    let a = f32::from(i) * std::f32::consts::PI / 8.0;
                    let k = if i % 2 == 0 { r } else { r * 0.45 };
                    format!("{:.1},{:.1}", cx + k * a.cos(), cy + k * a.sin())
                })
                .collect();
            format!(
                r##"<polygon id="ferimenty-flash" points="{}" fill="#ffd23f" opacity="0"/>"##,
                points.join(" ")
            )
        }),
        _ => String::new(),
    }
}

/// Encadena la segunda acción en la mitad final, a partir de donde quedó la primera.
fn chain(first: Vec<MotionTrack>, second: Vec<MotionTrack>, hero: Placed) -> Vec<MotionTrack> {
    let half = hero.size / 2.0;
    let (left, right) = (half - hero.x, (hero.width - hero.x - half).max(0.0));
    let (top, bottom) = (half - hero.y, (hero.height - hero.y - half).max(0.0));
    let squeeze = |mut t: MotionTrack, from: f32| {
        // Una pista que se repite ya cubre su tramo; no se comprime.
        if t.repeat <= 1 {
            t.keys.iter_mut().for_each(|k| k.t = from + k.t * 0.5);
        }
        t
    };
    let mut out: Vec<MotionTrack> = first.into_iter().map(|t| squeeze(t, 0.0)).collect();
    for next in second {
        let next = squeeze(next, 0.5);
        match out
            .iter_mut()
            .find(|t| t.target == next.target && t.repeat <= 1 && next.repeat <= 1)
        {
            Some(track) => {
                let Some(end) = track.keys.last().cloned() else {
                    continue;
                };
                track.keys.extend(next.keys.into_iter().map(|mut k| {
                    k.x = (k.x + end.x).clamp(left.min(0.0), right);
                    k.y = (k.y + end.y).clamp(top.min(0.0), bottom);
                    k.s *= end.s;
                    k
                }));
            }
            None => out.push(next),
        }
    }
    out
}

/// Lo que acaba pronto no se congela: un latido leve hasta el final.
fn linger(track: &mut MotionTrack) {
    let Some(end) = track.keys.last().cloned() else {
        return;
    };
    if track.repeat > 1 || end.o <= 0.0 || end.t > 0.95 {
        return;
    }
    let rest = 1.0 - end.t;
    for (at, grow) in [(0.25, 1.04), (0.5, 1.0), (0.75, 1.04), (1.0, 1.0)] {
        let mut beat = end.clone();
        beat.t = end.t + rest * at;
        beat.s = end.s * grow;
        track.keys.push(beat);
    }
}

/// Brota de su sitio y sube, creciendo un poco.
fn rise(hero: Placed) -> MotionTrack {
    let up = (hero.y - hero.size / 2.0).max(0.0);
    let mut keys = vec![key((0.05, 0.0, 0.0)), key((0.95, 0.0, -up * 0.7))];
    (keys[0].s, keys[1].s) = (0.6, 1.15);
    track("ferimenty-hero", keys)
}

/// Traslada el recorrido para que empiece en `base`, sin salir del lienzo.
fn start_from(track: &mut MotionTrack, base: &MotionKey, hero: Placed) {
    let Some(first) = track.keys.first().cloned() else {
        return;
    };
    let half = hero.size * base.s / 2.0;
    let (left, right) = (
        (half - hero.x).min(0.0),
        (hero.width - hero.x - half).max(0.0),
    );
    let (top, bottom) = (
        (half - hero.y).min(0.0),
        (hero.height - hero.y - half).max(0.0),
    );
    for k in &mut track.keys {
        k.x = (k.x - first.x + base.x).clamp(left, right);
        k.y = (k.y - first.y + base.y).clamp(top, bottom);
        k.s *= base.s;
    }
}

const FIGURE: &str = r#"<g class="k-"#;

fn actor_id(index: usize) -> String {
    format!("ferimenty-actor-{index}")
}

/// Centro horizontal de cada figura del reparto, en el orden del dibujo.
fn figures(html: &str) -> Vec<f32> {
    html.split(FIGURE)
        .skip(1)
        .filter_map(|rest| {
            let (_, at) = rest.split_once("transform=\"translate(")?;
            at.split(' ').next()?.parse().ok()
        })
        .collect()
}

fn name_figures(html: &str) -> String {
    let mut parts = html.split(FIGURE);
    let mut out = parts.next().unwrap_or_default().to_string();
    for (i, part) in parts.enumerate() {
        let _ = write!(out, r#"<g id="{}" class="k-{part}"#, actor_id(i));
    }
    out
}

/// Gesto breve de quien mira: se inclina hacia el suceso; en un golpe se sobresalta y con un canto
/// se mece.
fn react(target: &str, movement: Movement, x: f32, hero: Placed) -> MotionTrack {
    let toward = if hero.x < x { -1.0 } else { 1.0 };
    let pose = |t: f32, r: f32, y: f32| {
        let mut k = key((t, 0.0, y));
        k.r = r;
        k
    };
    let lean = toward * 7.0;
    let keys = match movement {
        Movement::Chocar => vec![
            pose(0.55, 0.0, 0.0),
            pose(0.62, -lean, -hero.height * 0.025),
            pose(0.72, 0.0, 0.0),
            pose(0.9, lean * 0.6, 0.0),
        ],
        Movement::Sonar => vec![pose(0.1, -5.0, 0.0), pose(0.9, 5.0, 0.0)],
        _ => vec![
            pose(0.2, 0.0, 0.0),
            pose(0.4, lean, 0.0),
            pose(0.75, lean, 0.0),
            pose(0.9, lean * 0.6, 0.0),
        ],
    };
    let mut t = track(target, keys);
    t.pivot = Some([0.5, 1.0]);
    if movement == Movement::Sonar {
        (t.repeat, t.yoyo) = (6, true);
    }
    t
}

/// Deja la pista quieta en su estado final.
fn rest(track: &mut MotionTrack) {
    if let Some(mut end) = track.keys.last().cloned() {
        end.t = 0.0;
        let mut held = end.clone();
        held.t = 1.0;
        track.keys = vec![end, held];
        (track.repeat, track.yoyo) = (1, false);
    }
}

/// Inserta configuración y runtime antes de `</body>` (o al final si no existe).
pub fn animate_html(html: &str, plan: &MotionPlan) -> String {
    let mut moving = plan.clone();
    if let Some(movement) = plan.movement.or(plan.settled)
        && plan.tracks.is_empty()
        && let Some(hero) = Placed::read(html, "ferimenty-hero")
    {
        moving.tracks = way(
            movement,
            hero,
            Placed::read(html, "ferimenty-other"),
            plan.until,
        );
        if let (Some(now), Some(then)) = (plan.movement, plan.then) {
            let other = Placed::read(html, "ferimenty-other");
            // Llegar ya es parte de recoger y de encontrar: avanzar antes lo atravesaría.
            if now == Movement::Avanzar && matches!(then, Movement::Recoger | Movement::Encontrar) {
                moving.tracks = way(then, hero, other, plan.until);
            } else {
                let second = way(then, hero, other, plan.until);
                moving.tracks = chain(std::mem::take(&mut moving.tracks), second, hero);
            }
        }
        // Humo, vapor o polvo: ni caen ni rebotan, tampoco por lo que venía de la toma anterior.
        let sinks = plan.airy
            && [plan.movement, plan.then, plan.settled]
                .into_iter()
                .flatten()
                .any(|m| {
                    matches!(
                        m,
                        Movement::Rebotar | Movement::Caer | Movement::Chocar | Movement::Derretir
                    )
                });
        if sinks {
            moving.tracks = vec![rise(hero)];
        }
        match (plan.movement, plan.settled.filter(|_| !sinks)) {
            (None, _) => moving.tracks.iter_mut().for_each(rest),
            (Some(now), Some(before)) if now == before && continues(now) => {
                moving.tracks.iter_mut().for_each(go_on);
            }
            // El movimiento nuevo arranca donde y como acabó el anterior.
            (Some(_), Some(before)) => {
                let ended = way(
                    before,
                    hero,
                    Placed::read(html, "ferimenty-other"),
                    plan.until,
                );
                for track in &mut moving.tracks {
                    if let Some(base) = ended
                        .iter()
                        .find(|t| t.target == track.target)
                        .and_then(|t| t.keys.last())
                    {
                        start_from(track, base, hero);
                    }
                }
            }
            _ => {}
        }
        moving
            .tracks
            .iter_mut()
            .filter(|t| t.target == "ferimenty-hero")
            .for_each(linger);
        let carried = plan.carried && Placed::read(html, "ferimenty-other").is_some();
        if carried {
            moving.tracks.retain(|t| t.target != "ferimenty-other");
            let along: Vec<MotionTrack> = moving
                .tracks
                .iter()
                .filter(|t| t.target == "ferimenty-hero")
                .map(|t| MotionTrack {
                    target: "ferimenty-other".into(),
                    ..t.clone()
                })
                .collect();
            moving.tracks.extend(along);
        }
        // Quien no hace la acción la mira y responde.
        if let Some(now) = plan.movement {
            for (i, x) in figures(html).into_iter().enumerate() {
                moving.tracks.push(react(&actor_id(i), now, x, hero));
            }
            let busy = matches!(
                now,
                Movement::Chocar | Movement::Recoger | Movement::Encontrar
            );
            if let Some(other) = Placed::read(html, "ferimenty-other")
                && plan.watcher
                && !busy
                && !carried
            {
                moving
                    .tracks
                    .push(react("ferimenty-other", now, other.x, hero));
            }
        }
        // La cámara y la entrada no deben sacar la cosa del cuadro ni ocultar su recorrido.
        moving.camera = CameraMove::None;
        moving.entrance = Entrance::None;
        moving.emphasis = Emphasis::None;
    }
    // Las piezas van detrás de la cosa; sin movimiento propio no hacen falta.
    let extra: String = Placed::read(html, "ferimenty-hero").map_or_else(String::new, |hero| {
        [plan.movement, plan.then]
            .into_iter()
            .flatten()
            .map(|m| effects(m, hero, Placed::read(html, "ferimenty-other")))
            .collect()
    });
    let marker = r#"<g id="ferimenty-hero""#;
    let with_effects = html.replacen(marker, &format!("{extra}{marker}"), 1);
    // Sin acción las figuras no necesitan nombre y el HTML queda como estaba.
    let named = if plan.movement.is_some() {
        name_figures(&with_effects)
    } else {
        with_effects
    };
    let named = match &plan.acting {
        Some(acting) => crate::actions::hand_over(&named, acting),
        None => named,
    };
    let html = named.as_str();
    let plan = &moving;
    let config = format!("window.__anim_cfg={};", plan.config_json());
    let mut tail = format!("<script>{config}</script>\n<script>{RUNTIME_JS}</script>\n");
    let mut hashes = vec![
        csp::script_hash_source(&config),
        csp::script_hash_source(RUNTIME_JS),
    ];
    if let Some(acting) = &plan.acting {
        let steps = format!(
            "window.__acciones={};",
            acting.to_string().replace('<', "\\u003c")
        );
        for script in [steps.as_str(), crate::actions::ACTIONS_JS] {
            hashes.push(csp::script_hash_source(script));
            tail.push_str(&format!("<script>{script}</script>\n"));
        }
    }
    // Sin aceleración el HTML es idéntico al de siempre.
    if (plan.pace - 1.0).abs() > 1e-3 {
        let paced = format!(
            "(function(){{var f=window.__setTime;window.__setTime=function(t){{return f(t*{:.4});}};}})();",
            plan.pace
        );
        hashes.push(csp::script_hash_source(&paced));
        tail.push_str(&format!("<script>{paced}</script>\n"));
    }
    // ENT-2: la CSP de la escena autoriza solo estos scripts, por hash.
    let html = csp::allow_scripts(html, &hashes);
    let html = html.as_str();
    match html.rfind("</body>") {
        Some(i) => format!("{}{}{}", &html[..i], tail, &html[i..]),
        None => format!("{html}{tail}"),
    }
}

/// Etiqueta corta y estable (FNV-1a de 64 bits) de lo que determina los fotogramas: HTML animado,
/// tamaño y fps. Sirve para la clave de caché del clip.
pub fn motion_tag(animated_html: &str, (w, h): (u32, u32), fps: u32) -> String {
    let mut x: u64 = 0xcbf2_9ce4_8422_2325;
    for b in animated_html
        .bytes()
        .chain(format!("|{w}x{h}|{fps}|{MOTION_VERSION}").bytes())
    {
        x ^= u64::from(b);
        x = x.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{x:016x}")
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_movement_travels_inside_the_canvas() {
        use super::{Movement, Placed, trajectory};
        let html = r#"<g id="ferimenty-hero" data-box="540 900 600 1080 1920">"#;
        let hero = Placed::read(html, "ferimenty-hero").expect("sitio");
        assert!(Placed::read(html, "ferimenty-other").is_none());
        for movement in [
            Movement::Caer,
            Movement::Avanzar,
            Movement::Chocar,
            Movement::Rebotar,
            Movement::Alejarse,
            Movement::Encoger,
            Movement::Crecer,
            Movement::Girar,
            Movement::Balancear,
        ] {
            let tracks = trajectory(movement, hero, None);
            let keys = &tracks[0].keys;
            let (first, last) = (keys[0], keys[keys.len() - 1]);
            assert_ne!(
                (first.x, first.y, first.s, first.r),
                (last.x, last.y, last.s, last.r),
                "{movement:?}"
            );
            for k in keys {
                assert!(
                    (240.0..=840.0).contains(&(540.0 + k.x * 0.99)),
                    "{movement:?}"
                );
                assert!((300.0..=1620.0).contains(&(900.0 + k.y)), "{movement:?}");
            }
        }
        // Con dos objetos, los dos se mueven.
        let mut other = hero;
        (other.x, other.size) = (900.0, 200.0);
        let crash = trajectory(Movement::Chocar, hero, Some(other));
        let targets: Vec<&str> = crash.iter().map(|t| t.target.as_str()).collect();
        assert_eq!(
            targets,
            ["ferimenty-hero", "ferimenty-other", "ferimenty-flash"]
        );
    }

    #[test]
    fn watchers_lean_to_the_event_and_a_crash_flashes() {
        use super::{Movement, Placed, figures, name_figures, react, trajectory};
        let html = r#"<g class="k-cuerpo" transform="translate(200 900) scale(3)"></g><g id="ferimenty-hero" data-box="700 900 300 1080 1920">"#;
        assert_eq!(figures(html), [200.0]);
        assert!(name_figures(html).contains(r#"<g id="ferimenty-actor-0" class="k-cuerpo""#));
        let hero = Placed::read(html, "ferimenty-hero").expect("sitio");
        let gesture = react("ferimenty-actor-0", Movement::Encontrar, 200.0, hero);
        assert!(gesture.keys.iter().any(|k| k.r > 0.0));
        let crash = trajectory(Movement::Chocar, hero, Some(hero));
        assert!(crash.iter().any(|t| t.target == "ferimenty-flash"));
    }

    #[test]
    fn a_settled_thing_stays_where_the_movement_left_it() {
        use super::{Movement, Placed, rest, trajectory};
        let html = r#"<g id="ferimenty-hero" data-box="540 900 600 1080 1920">"#;
        let hero = Placed::read(html, "ferimenty-hero").expect("sitio");
        let mut track = trajectory(Movement::Encoger, hero, None).remove(0);
        rest(&mut track);
        assert_eq!(track.keys.len(), 2);
        assert!(track.keys.iter().all(|k| (k.s - 0.35).abs() < 1e-6));
    }

    #[test]
    fn new_families_fill_the_shot_and_chain_in_order() {
        use super::{Movement, Placed, chain, linger, trajectory};
        assert_eq!(
            Movement::sequence("La boya se desinfla y luego brilla."),
            [Movement::Desinflarse, Movement::Brillar]
        );
        assert_eq!(
            Movement::from_text("El baúl no cabe por la escotilla."),
            Some(Movement::Empujar)
        );
        assert_eq!(
            Movement::from_text("La campana suena."),
            Some(Movement::Sonar)
        );
        let html = r#"<g id="ferimenty-hero" data-box="540 900 600 1080 1920">"#;
        let hero = Placed::read(html, "ferimenty-hero").expect("sitio");
        let both = chain(
            trajectory(Movement::Caer, hero, None),
            trajectory(Movement::Encoger, hero, None),
            hero,
        );
        assert_eq!(both.len(), 1);
        assert!(both[0].keys.windows(2).all(|k| k[0].t <= k[1].t));
        let mut track = trajectory(Movement::Caer, hero, None).remove(0);
        linger(&mut track);
        assert!((track.keys.last().expect("clave").t - 1.0).abs() < 1e-6);
    }

    #[test]
    fn a_verb_gives_a_path_only_when_it_is_not_denied() {
        use super::Movement;
        for (text, movement) in [
            ("desplomarse", Some(Movement::Caer)),
            ("rebota dos veces", Some(Movement::Rebotar)),
            ("se derrite", Some(Movement::Derretir)),
            ("no vuela", None),
            ("volvió a la repisa", None),
            ("convertirse en mariposa", None),
        ] {
            assert_eq!(Movement::from_text(text), movement, "{text}");
        }
    }

    use super::*;

    fn spec() -> SceneSpec {
        let s = include_str!("../../ferimenty-domain/src/model/fixtures/scene_spec_duo.json");
        serde_json::from_str(s).unwrap()
    }

    #[test]
    fn word_timing_closes_lips_and_changes_turn_in_a_pause() {
        use ferimenty_domain::{AlignedWord, Emotion};
        let mut plan = motion_for_spec(&spec(), 4., None);
        let word = |t: &str, start, end| AlignedWord {
            texto: t.into(),
            inicio_seg: start,
            fin_seg: end,
        };
        plan.sync_voice(
            &[],
            &[word("mou", 0., 1.), word("ya", 2., 3.)],
            Emotion::Calm,
        );
        let cfg: serde_json::Value = serde_json::from_str(&plan.config_json()).unwrap();
        let voice = &cfg["voice"];
        assert_eq!(voice["turn"], 0.375);
        assert_eq!(voice["curve"][5][1], 0);
        assert_eq!(voice["curve"][20][1], 2);
        assert_eq!(voice["curve"][60][0], 0);
        assert_eq!(voice["curve"][110][1], 3);
        assert!(!voice.to_string().contains("mou"));
    }

    #[test]
    fn plan_is_derived_from_the_spec_and_deterministic() {
        let s = spec();
        let a = motion_for_spec(&s, 3.0, None);
        assert_eq!(a, motion_for_spec(&s, 3.0, None));
        let quote = VisualAction {
            form: Some("cita".into()),
            ..VisualAction::default()
        };
        assert_eq!(
            motion_for_spec(&s, 3.0, Some(&quote)).entrance,
            Entrance::Fade
        );
        assert_eq!(a.camera, s.camera.movement);
        assert!(a.hero_selector.is_some() || s.hero == "title");
    }

    #[test]
    fn art_motion_replaces_the_default_entrance_and_travels_to_the_runtime() {
        let mut s = spec();
        s.art = Some(ferimenty_domain::SceneArt {
            viewbox: "0 0 540 960".into(),
            svg: "<g id=\"d\"/>".into(),
            motion: Some(
                serde_json::from_value(
                    serde_json::json!({"tracks":[{"target":"d","keys":[{"t":0,"x":-5},{"t":1}]}]}),
                )
                .unwrap(),
            ),
        });
        let plan = motion_for_spec(&s, 3.0, None);
        assert_eq!(plan.entrance, Entrance::None);
        assert_eq!(plan.tracks.len(), 1);
        let out = animate_html("<html><body></body></html>", &plan);
        assert!(out.contains("\"tracks\":[{\"target\":\"d\""), "{out}");
        // Sin pistas se conserva la entrada de siempre.
        assert_ne!(motion_for_spec(&spec(), 3.0, None).entrance, Entrance::None);
    }

    #[test]
    fn animated_html_injects_config_and_runtime_once() {
        let html = "<html><body><div id=\"s1-root\"></div></body></html>";
        let out = animate_html(html, &motion_for_spec(&spec(), 2.0, None));
        assert_eq!(out.matches("window.__anim_cfg=").count(), 1);
        assert!(out.contains("window.__setTime"));
        assert!(out.ends_with("</body></html>"));
    }

    #[test]
    fn the_policy_of_the_page_allows_exactly_the_two_motion_scripts() {
        // ENT-2: la meta CSP de la escena estática se extiende con los hashes del motor animado.
        let base = format!(
            "<html><head>{}</head><body></body></html>",
            csp::scene_meta(&[csp::script_hash_source("static()")])
        );
        let plan = motion_for_spec(&spec(), 2.0, None);
        let out = animate_html(&base, &plan);
        let cfg = format!("window.__anim_cfg={};", plan.config_json());
        for js in [cfg.as_str(), RUNTIME_JS, "static()"] {
            assert!(
                out.contains(&csp::script_hash_source(js)),
                "falta el hash de {js:.30}"
            );
        }
        assert_eq!(out.matches("<script>").count(), 2);
        assert!(out.contains(&format!("<script>{cfg}</script>")));
        assert!(!out.contains("unsafe-eval"));
    }

    #[test]
    fn runtime_has_no_wall_clock_randomness_or_network() {
        for banned in [
            "Date.now",
            "Math.random",
            "setTimeout",
            "setInterval",
            "requestAnimationFrame",
            "fetch(",
            "XMLHttpRequest",
            "will-change",
            "performance.now",
            "new Date",
        ] {
            let code = RUNTIME_JS.split_once("*/").map_or(RUNTIME_JS, |(_, c)| c);
            assert!(!code.contains(banned), "el runtime usa {banned}");
        }
    }

    #[test]
    fn tag_changes_with_html_size_and_fps() {
        let a = motion_tag("x", (10, 20), 30);
        assert_eq!(a, motion_tag("x", (10, 20), 30));
        assert_ne!(a, motion_tag("y", (10, 20), 30));
        assert_ne!(a, motion_tag("x", (10, 21), 30));
        assert_ne!(a, motion_tag("x", (10, 20), 24));
    }

    #[test]
    fn smoke_never_sinks_and_content_travels_with_its_container() {
        use super::{Movement, animate_html, motion_for_spec};
        let html = r#"<body><svg><g id="ferimenty-other" data-box="500 900 200 1080 1920"></g><g id="ferimenty-hero" data-box="500 1000 300 1080 1920"></g></svg></body>"#;
        let mut spec = spec();
        spec.props = vec![
            serde_json::from_value(
                serde_json::json!({"id": "fm-monton-monedas", "slot": "center",
                "faces": "inside"}),
            )
            .expect("prop"),
        ];
        let mut plan = motion_for_spec(&spec, 3.0, None);
        (plan.movement, plan.airy) = (None, true);
        plan.settled = Some(Movement::Caer);
        // El suelo quedaría 424 px más abajo.
        assert!(!animate_html(html, &plan).contains(r#""y":424"#));
        (plan.movement, plan.settled, plan.airy) = (Some(Movement::Avanzar), None, false);
        let moved = animate_html(html, &plan);
        assert!(moved.contains(r#""target":"ferimenty-other""#), "{moved}");
    }
}
