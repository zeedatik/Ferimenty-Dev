//! Motor `animated_html` (contrato v11): presets de movimiento derivados de la `SceneSpec` y el
//! runtime JavaScript que los evalúa como función pura del tiempo.
//!
//! No toca el compilador de escenas: parte del HTML estático que ya produce `compile_to_html` y le
//! añade, antes de `</body>`, la configuración y el runtime. El navegador fija `t` con
//! `window.__setTime(t)` fotograma a fotograma (seek determinista). Contrato en
//! `docs/contratos/CAMBIO-11.md`.

use ferimenty_domain::logic::csp;
use ferimenty_domain::{CameraMove, SceneSpec, Template, VisualAction};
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
    MotionPlan {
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

/// Inserta configuración y runtime antes de `</body>` (o al final si no existe).
pub fn animate_html(html: &str, plan: &MotionPlan) -> String {
    let config = format!("window.__anim_cfg={};", plan.config_json());
    let tail = format!("<script>{config}</script>\n<script>{RUNTIME_JS}</script>\n");
    // ENT-2: la CSP de la escena autoriza solo estos dos scripts, por hash.
    let html = csp::allow_scripts(
        html,
        &[
            csp::script_hash_source(&config),
            csp::script_hash_source(RUNTIME_JS),
        ],
    );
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
}
