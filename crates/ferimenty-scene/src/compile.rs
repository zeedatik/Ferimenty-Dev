//! `compile_to_html`: spec -> HTML estático determinista (<= 150 líneas). Sin red ni animaciones;
//! el único script es una constante que expone métricas del DOM (`window.__scene`).

use crate::composition;
use crate::layout::{self, Item};
use crate::svg::sanitize_svg;
use ferimenty_domain::logic::csp;
use ferimenty_domain::{SceneSpec, Staging, Surface};
use ferimenty_playbook::{AssetCatalog, CharacterArt, StyleTokens};
use regex::Regex;
use std::collections::BTreeSet;
use std::fmt::Write;

/// Resultado de compilar una escena.
#[derive(Clone, Debug, PartialEq)]
pub struct CompiledScene {
    pub html: String,
    /// Id del elemento raíz a capturar (`<scene_id>-root`).
    pub root_id: String,
    pub expected_size: (u32, u32),
    /// El HTML define `window.__scene` (`ready` y `metrics()`); ver docs/contratos/NOTAS-N2a.md.
    pub metrics_script_present: bool,
}

const SCRIPT: &str = "window.__scene={ready:document.fonts.ready.then(()=>true),metrics:()=>[...document.querySelectorAll('[data-m]')].map(e=>{const r=e.getBoundingClientRect();return{id:e.id,kind:e.dataset.m,cropBottom:e.hasAttribute('data-crop-bottom'),x:r.x,y:r.y,w:r.width,h:r.height,sw:e.scrollWidth,cw:e.clientWidth}})};";

fn n(x: f32) -> String {
    let s = format!("{x:.1}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" || s.is_empty() {
        "0".into()
    } else {
        s.to_string()
    }
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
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

struct Ctx<'a> {
    sid: String,
    cat: &'a AssetCatalog,
    need: BTreeSet<String>,
}

impl Ctx<'_> {
    fn href(&mut self, dom: &str) -> String {
        self.need.insert(dom.to_string());
        format!("#{}-{dom}", self.sid)
    }
    fn use_(&mut self, dom: &str, x: f32, y: f32, w: f32, h: f32) -> String {
        format!(
            "<use href=\"{}\" x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\"/>",
            esc(&self.href(dom)),
            n(x),
            n(y),
            n(w),
            n(h)
        )
    }
}

/// Figura de línea en el espacio de colocación del personaje.
fn stick_figure(cx: &mut Ctx, spec: &SceneSpec, it: &Item, out: &mut String) {
    let c = &spec.cast[it.idx];
    let s = it.size;
    let full = it.feet > 0.0;
    let y = if full { it.cy } else { it.cy - 0.22 * s };
    let radius = if full { 0.24 } else { 0.19 };
    let shoulder = if full { 0.39 } else { 0.28 };
    let hip = if full { 0.72 } else { 0.48 };
    let feet = if full { it.feet / s } else { 0.68 };
    let (left_y, right_y) = match c.pose.as_str() {
        "corre" | "marcha" => (shoulder - 0.12, shoulder + 0.12),
        "senala" | "point" => (shoulder + 0.18, shoulder - 0.10),
        "senala-arriba" => (shoulder + 0.18, -0.26),
        "levanta-mano" => (shoulder + 0.18, shoulder - 0.38),
        "guardia" | "jump" | "cover" => (shoulder - 0.15, shoulder - 0.15),
        _ => (shoulder + 0.19, shoulder + 0.19),
    };
    let stride = if matches!(c.pose.as_str(), "corre" | "marcha") {
        0.33
    } else {
        0.21
    };
    let shadow = cx.use_(
        "sh",
        it.cx - 0.30 * s,
        y + (feet - 0.30) * s,
        0.60 * s,
        0.60 * s,
    );
    let _ = writeln!(out, "{shadow}");
    let _ = write!(
        out,
        r#"<g class="k-{}" data-stickman="true" transform="translate({} {})"><path d="M0 {} V{} M{} {} L0 {} L{} {} M{} {} L0 {} L{} {}" fill="none" stroke="var(--fg)" stroke-width="{}" stroke-linecap="round" stroke-linejoin="round"/><circle r="{}" fill="var(--skin)" stroke="var(--fg)" stroke-width="{}"/>"#,
        ident(&c.id),
        n(it.cx),
        n(y),
        n(radius * s),
        n(hip * s),
        n(-0.25 * s),
        n(left_y * s),
        n(shoulder * s),
        n(0.25 * s),
        n(right_y * s),
        n(-stride * s),
        n(feet * s),
        n(hip * s),
        n(stride * s),
        n(feet * s),
        n(0.033 * s),
        n(radius * s),
        n(0.021 * s)
    );
    for (dx, dy) in [(-0.25, left_y), (0.25, right_y)] {
        let _ = write!(
            out,
            r#"<circle data-hand="round" cx="{}" cy="{}" r="{}" fill="var(--fg)"/>"#,
            n(dx * s),
            n(dy * s),
            n(0.045 * s)
        );
    }
    let face = radius * 2.4 * s;
    if let Some(look) = &c.look {
        let hair = crate::cast_art::hair_shape(look);
        let _ = writeln!(
            out,
            r#"<path d="{hair}" fill="var(--ink)" transform="translate(0 {}) scale({})"/>"#,
            n(-0.08 * s),
            n(0.008 * s)
        );
    }
    out.push_str(&cx.use_(
        &format!("f-{}", c.expression),
        -face / 2.0,
        -face / 2.0,
        face,
        face,
    ));
    if let Some(outfit) = &c.outfit {
        let symbol = format!("o-{outfit}");
        if cx.cat.symbol(&symbol).is_some() {
            out.push_str(&cx.use_(&symbol, -face / 2.0, -face / 2.0, face, face));
        }
    }
    out.push_str("</g>\n");
}

fn cast_from_behind(spec: &SceneSpec, it: &Item, style: CharacterArt, out: &mut String) {
    let look = spec.cast[it.idx].look.as_ref();
    let (skin, coat) = look.map_or(("#b67a5c", "#3d628b"), crate::cast_art::rider_colors);
    let hair_color = look.map_or("var(--ink)", crate::cast_art::hair_color);
    let hair = look.map_or(
        "M-18 5Q-21-26 1-29Q23-27 20 6Z",
        crate::cast_art::hair_shape,
    );
    let _ = write!(
        out,
        r#"<g transform="translate({} {}) scale({})">"#,
        n(it.cx),
        n(it.cy),
        n(it.size / 100.0)
    );
    match style {
        _ if look.is_some_and(|look| look.species.is_some()) => {
            if let Some(look) = look {
                crate::cast_art::from_behind(out, look, 115);
            }
        }
        CharacterArt::Human | CharacterArt::Comic => {
            crate::cast_art::alternate_views(
                out,
                &spec.cast[it.idx],
                ferimenty_domain::FigureView::Back,
                115,
                style == CharacterArt::Comic,
            );
        }
        CharacterArt::Stickman => {
            let _ = write!(
                out,
                r#"<circle cy="-9" r="19" fill="var(--tok-beige)" stroke="var(--ink)" stroke-width="5"/><path d="{hair}" fill="var(--ink)"/><path d="M0 12V67M-28 52L0 31L28 52M-19 115L0 67L19 115" fill="none" stroke="var(--ink)" stroke-width="7" stroke-linecap="round"/><path d="M-16 35Q0 25 16 35" stroke="{coat}" stroke-width="9" stroke-linecap="round"/>"#
            );
        }
        CharacterArt::Pixel => {
            let _ = write!(
                out,
                r#"<path d="M-12-28H12V-22H20V5H-20V-22H-12Z" fill="{hair_color}"/><path d="M-16 56H18V115H5V79H-3V115H-16Z" fill="var(--ink)"/><path d="M-7 5H8V20H-7Z" fill="{skin}"/><path d="M-18 18H19V25H28V62H-27V25H-18Z" fill="{coat}"/><path d="M-16 28H17V34H-16Z" fill="var(--fg)" opacity=".3"/>"#
            );
        }
        _ => {
            let _ = write!(
                out,
                r#"<path d="M-13 55L-16 112H-3L3 73L8 112H22L15 53Z" fill="var(--ink)"/><path d="M-23 29Q-17 14 0 14Q17 14 23 29L19 61H-17Z" fill="{coat}" stroke="var(--ink)" stroke-width="3" stroke-linejoin="round"/><path d="M-6 0H8V20H-6Z" fill="{skin}"/><ellipse cy="-8" rx="19" ry="21" fill="{skin}"/><path d="M-15 0Q-24-21-11-27Q8-34 18-17Q24-5 14 6Q3 14-10 7Z" fill="{hair_color}"/><path d="{hair}" fill="{hair_color}"/><path d="M-21 31L-30 56M22 31L29 53" stroke="{coat}" stroke-width="9" stroke-linecap="round"/><path d="M-4 29L-1 51" stroke="var(--fg)" opacity=".32" stroke-width="2"/>"#
            );
        }
    }
    out.push_str("</g>\n");
}

fn cast_svg(cx: &mut Ctx, spec: &SceneSpec, it: &Item, style: CharacterArt, out: &mut String) {
    // Un actor no humano tiene su propio cuerpo en todos los estilos.
    let other = spec.cast[it.idx]
        .look
        .is_some_and(|look| look.species.is_some());
    if style == CharacterArt::Stickman && !other {
        stick_figure(cx, spec, it, out);
        return;
    }
    let c = &spec.cast[it.idx];
    let s = it.size;
    if style != CharacterArt::Legacy || other {
        let full = it.feet > 0.0;
        let size = if full { s } else { 0.62 * s };
        let y = if full { it.cy } else { it.cy - 0.33 * s };
        let feet = if full {
            (100.0 * it.feet / size).round() as i32
        } else {
            118
        };
        let _ = write!(
            out,
            r#"<g class="k-{}" transform="translate({} {}) scale({})">"#,
            ident(&c.id),
            n(it.cx),
            n(y),
            n(size / 100.0)
        );
        let stage = spec.composition.as_ref().and_then(|comp| comp.staging);
        let pose = match (stage, it.idx) {
            (Some(Staging::OpenDoor), _) => "door",
            (Some(Staging::SitDown), _) => "sit",
            (Some(Staging::PickUp), _) => "pickup",
            (Some(Staging::ClimbStairs), _) => "stairs",
            (Some(Staging::Hammer), _) => "hammer",
            (Some(Staging::Presenting | Staging::Handoff), 0) => "offer",
            (Some(Staging::Handoff), _) => "receive",
            (Some(Staging::Conversation), 0) => "speak",
            (Some(Staging::Conversation | Staging::Presenting), _) => "listen",
            (Some(Staging::Facing), _) => "gaze",
            (Some(Staging::Embrace), _) => "embrace",
            _ => &c.pose,
        };
        let detailed = matches!(style, CharacterArt::Human | CharacterArt::Comic);
        if detailed {
            crate::cast_art::environment(out, pose);
            let emotion = match c.expression.as_str() {
                "happy" | "joy" | "relieved" => "smile",
                "sad" | "worried" => "sad",
                "surprised" => "surprise",
                "scared" => "fear",
                _ => "rest",
            };
            let action = match pose {
                "door" | "sit" | "pickup" | "stairs" | "hammer" => pose,
                "offer" | "receive" | "speak" | "listen" | "gaze" | "embrace" | "levanta-mano"
                | "senala-arriba" | "senala" | "entrando" | "corre" | "marcha" | "escribe" => pose,
                _ => "rest",
            };
            let _ = write!(
                out,
                r#"<g data-performer="{}" data-action="{action}" data-emotion="{emotion}" data-unit="{}" data-stage="{} {} {feet}">"#,
                it.idx,
                n(size / 100.),
                n(it.cx),
                n(y)
            );
        }
        let view = spec
            .viewpoint
            // Las vistas alternas no dibujan la edad ni los pies descalzos.
            .filter(|_| c.look.is_none_or(|l| l.age.is_none() && !l.barefoot))
            .filter(|_| detailed && !other && spec.cast.len() == 1 && stage.is_none());
        if view.is_some() {
            out.push_str(r#"<g data-forward="" display="none">"#);
        }
        let mirrored = detailed && it.idx == 1 && pose != c.pose;
        if mirrored {
            out.push_str(r#"<g transform="scale(-1 1)">"#);
        }
        crate::cast_art::figure(
            out,
            style,
            &c.id,
            if detailed { pose } else { &c.pose },
            &c.expression,
            feet,
            c.look.as_ref(),
        );
        if mirrored {
            out.push_str("</g>");
        }
        if let Some(outfit) = &c.outfit {
            let symbol = format!("o-{outfit}");
            if cx.cat.symbol(&symbol).is_some() {
                out.push_str(r#"<g data-part="accessory">"#);
                out.push_str(&cx.use_(&symbol, -28.0, -29.0, 56.0, 56.0));
                out.push_str("</g>");
            }
        }
        if let Some(view) = view {
            out.push_str("</g>");
            crate::cast_art::alternate_views(out, c, view, feet, style == CharacterArt::Comic);
        }
        if detailed {
            out.push_str("</g>");
        }
        out.push_str("</g>\n");
        return;
    }
    let dir = if c.slot == "right" { -1.0 } else { 1.0 };
    // Los parámetros de la pose viven en el catálogo (`pose_defs`); una pose desconocida se dibuja de frente.
    let def = cx
        .cat
        .pose_defs
        .get(c.pose.as_str())
        .or_else(|| cx.cat.pose_defs.get("front"));
    let (rot, dy, sx, sy, shadow, arms, face_dx) =
        def.map_or((0.0, 0.0, 1.0, 1.0, 1.0, "a-down".to_string(), 0.0), |d| {
            (
                d.rot * dir,
                d.dy * s,
                d.sx,
                d.sy,
                d.shadow,
                d.arms.clone(),
                d.face_dx * dir * s,
            )
        });
    let body = c
        .body
        .as_deref()
        .filter(|b| cx.cat.symbol(&format!("bd-{b}")).is_some());
    // la sombra va en los pies si hay cuerpo entero, bajo la cabeza si es un busto
    let shadow_dy = if body.is_some() && it.feet > 0.0 {
        it.feet - 0.01 * s
    } else {
        0.42 * s
    };
    let sh = cx.use_(
        "sh",
        it.cx - 0.45 * s * shadow,
        it.cy + shadow_dy - 0.45 * s,
        0.9 * s * shadow,
        0.9 * s,
    );
    let _ = writeln!(out, "{sh}");
    let _ = write!(
        out,
        "<g class=\"k-{}\" transform=\"translate({} {}) rotate({}) scale({} {})\">",
        ident(&c.id),
        n(it.cx),
        n(it.cy + dy),
        n(rot),
        n(sx),
        n(sy)
    );
    let h = -s / 2.0;
    if let Some(b) = body {
        let _ = write!(
            out,
            "<use href=\"{}\" x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\"/>",
            cx.href(&format!("bd-{b}")),
            n(h),
            n(h),
            n(s),
            n(1.8 * s)
        );
    }
    if !arms.is_empty() {
        if body.is_some() {
            // con cuerpo, los brazos cuelgan de los hombros
            let _ = write!(
                out,
                "<g transform=\"translate(0 {}) scale(0.8 1)\">{}</g>",
                n(0.4 * s),
                cx.use_(&arms, h, h, s, s)
            );
        } else {
            out.push_str(&cx.use_(&arms, h, h, s, s));
        }
    }
    out.push_str(&cx.use_(&format!("c-{}", c.id), h, h, s, s));
    out.push_str(&cx.use_(&format!("f-{}", c.expression), h + face_dx, h, s, s));
    // Con atuendo explícito (v10) se dibuja ese; sin él, la superposición propia del personaje.
    let ov = match c.outfit.as_deref() {
        Some(id) if cx.cat.symbol(&format!("o-{id}")).is_some() => format!("o-{id}"),
        Some(_) => String::new(),
        None => format!("c-{}-o", c.id),
    };
    if cx.cat.symbol(&ov).is_some() {
        out.push_str(&cx.use_(&ov, h, h, s, s));
    }
    out.push_str("</g>\n");
}

fn prop_art(symbol: String) -> String {
    match symbol.strip_prefix("p-ic-") {
        Some(id) => format!("p-scene-ic-{id}"),
        None => symbol,
    }
}

fn fragment_svg(cx: &mut Ctx, spec: &SceneSpec, [x, y, s]: [f32; 3], out: &mut String) {
    let Some(f) = &spec.fragment else { return };
    let Ok(clean) = sanitize_svg(&f.svg) else {
        return;
    };
    let (re_id, re_href, re_url) = (
        Regex::new(r#" id="([A-Za-z][A-Za-z0-9_-]*)""#).expect("re"),
        Regex::new(r##"href="#([A-Za-z][A-Za-z0-9_-]*)""##).expect("re"),
        Regex::new(r"url\(#([A-Za-z][A-Za-z0-9_-]*)\)").expect("re"),
    );
    let own: Vec<String> = re_id
        .captures_iter(&clean)
        .map(|c| c[1].to_string())
        .collect();
    let sid = cx.sid.clone();
    let body = re_id
        .replace_all(&clean, |c: &regex::Captures| {
            format!(" id=\"{sid}-{}\"", &c[1])
        })
        .into_owned();
    let body = re_url
        .replace_all(&body, |c: &regex::Captures| {
            format!("url(#{sid}-{})", &c[1])
        })
        .into_owned();
    let mut need = Vec::new();
    let body = re_href
        .replace_all(&body, |c: &regex::Captures| {
            let name = &c[1];
            let name = name.strip_prefix(&format!("{sid}-")).unwrap_or(name);
            if own.iter().any(|o| o == name) {
                format!("href=\"#{sid}-{name}\"")
            } else if let Some(dom) = cx.cat.resolve_ref(name) {
                let dom = prop_art(dom);
                need.push(dom.clone());
                format!("href=\"#{sid}-{dom}\"")
            } else {
                "href=\"#\"".to_string()
            }
        })
        .into_owned();
    cx.need.extend(need);
    let _ = writeln!(
        out,
        "<svg x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" viewBox=\"{}\" overflow=\"hidden\" data-fragment=\"{}\">{body}</svg>",
        n(x - s / 2.0),
        n(y - s / 2.0),
        n(s),
        n(s),
        esc(&f.viewbox),
        esc(&f.slot)
    );
}

/// Dibuja un icono de plantilla de información: un personaje (busto con cara) o un prop.
fn icon_svg(
    cx: &mut Ctx,
    id: &str,
    x: f32,
    y: f32,
    size: f32,
    style: CharacterArt,
    out: &mut String,
) {
    let h = -size / 2.0;
    if cx.cat.cast.contains_key(id) {
        if !matches!(style, CharacterArt::Legacy | CharacterArt::Stickman) {
            let _ = write!(
                out,
                r#"<g class="k-{}" transform="translate({} {}) scale({})">"#,
                ident(id),
                n(x),
                n(y - size * 0.28),
                n(size / 160.0)
            );
            crate::cast_art::figure(out, style, id, "front", "neutral", 118, None);
            out.push_str("</g>");
            return;
        }
        let _ = write!(
            out,
            "<g class=\"k-{}\" transform=\"translate({} {})\">",
            ident(id),
            n(x),
            n(y)
        );
        out.push_str(&cx.use_(&format!("c-{id}"), h, h, size, size));
        out.push_str(&cx.use_("f-neutral", h, h, size, size));
        let ov = format!("c-{id}-o");
        if cx.cat.symbol(&ov).is_some() {
            out.push_str(&cx.use_(&ov, h, h, size, size));
        }
        out.push_str("</g>\n");
    } else if cx.cat.symbol(&format!("p-{id}")).is_some() {
        let symbol = format!("p-{id}");
        let symbol = if matches!(style, CharacterArt::Legacy | CharacterArt::Stickman) {
            symbol
        } else {
            prop_art(symbol)
        };
        let u = cx.use_(&symbol, x - size / 2.0, y - size / 2.0, size, size);
        let _ = writeln!(out, "{u}");
    }
}

/// Plantillas de información (`flow-steps`, `data-figures`, `compare-split`): tarjetas, figuras y
/// rótulos de texto dibujados por código.
fn info_art(
    cx: &mut Ctx,
    spec: &SceneSpec,
    st: &StyleTokens,
    art: &mut String,
    labels: &mut String,
    (w, h, vert): (f32, f32, bool),
) {
    let g = crate::info::geometry(spec, st, w, h, vert);
    let sid = cx.sid.clone();
    if let Some(fr) = g.rects.last() {
        let _ = writeln!(
            art,
            "<rect x=\"0\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"var(--ink)\" opacity=\".16\"/><rect x=\"0\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"var(--ac)\" opacity=\".7\"/>",
            n(fr[1]),
            n(w),
            n(fr[3] - fr[1]),
            n(fr[1]),
            n(w),
            n(0.005 * h)
        );
        if spec.template == ferimenty_domain::Template::FlowSteps && !g.rows.is_empty() {
            // pista de progreso: un tramo por paso
            let k = g.rows.len() as f32;
            let (x0, gap) = (0.08 * w, 0.015 * w);
            let seg = (0.84 * w - gap * (k - 1.0)) / k;
            for i in 0..g.rows.len() {
                let _ = writeln!(
                    art,
                    "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"{}\" fill=\"var(--ac)\"/>",
                    n(x0 + i as f32 * (seg + gap)),
                    n(fr[1] + 0.07 * h),
                    n(seg),
                    n(0.016 * h),
                    n(0.008 * h)
                );
            }
        }
    }
    match spec.template {
        ferimenty_domain::Template::FlowSteps => {
            let last = g.rows.len().saturating_sub(1);
            for (i, r) in g.rows.iter().enumerate() {
                let rh = r.rect[3] - r.rect[1];
                let _ = writeln!(
                    art,
                    "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"{}\" fill=\"var(--fg)\" opacity=\"{}\"/>",
                    n(r.rect[0]),
                    n(r.rect[1]),
                    n(r.rect[2] - r.rect[0]),
                    n(rh),
                    n(rh * 0.18),
                    if i == last { ".18" } else { ".10" }
                );
                let _ = writeln!(
                    art,
                    "<circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"var(--ac)\" stroke=\"var(--ink)\" stroke-width=\"5\"/>",
                    n(r.disc[0]),
                    n(r.disc[1]),
                    n(r.disc[2])
                );
                if let Some(id) = r.icon_id.as_deref() {
                    icon_svg(
                        cx,
                        id,
                        r.icon[0],
                        r.icon[1],
                        r.icon[2],
                        st.character_art,
                        art,
                    );
                }
                if i < last {
                    let (x, y) = (r.disc[0], r.rect[3]);
                    let _ = writeln!(
                        art,
                        "<polygon points=\"{} {} {} {} {} {}\" fill=\"var(--ac)\"/>",
                        n(x - 0.02 * h),
                        n(y + 0.002 * h),
                        n(x + 0.02 * h),
                        n(y + 0.002 * h),
                        n(x),
                        n(y + 0.022 * h)
                    );
                }
                let _ = writeln!(
                    labels,
                    "<div class=\"nm\" style=\"left:{}px;top:{}px;font-size:{}px\">{}</div>",
                    n(r.disc[0]),
                    n(r.disc[1]),
                    n(r.disc[2] * 1.25),
                    i + 1
                );
                let _ = writeln!(
                    labels,
                    "<div class=\"pl\" data-m=\"label\" id=\"{sid}-pl{i}\" style=\"left:{}px;top:{}px;width:{}px;font-size:{}px\">{}</div>",
                    n(r.text[0]),
                    n(r.text[1]),
                    n(r.text[2]),
                    n(g.font_px * 1.05),
                    esc(&r.label)
                );
            }
        }
        ferimenty_domain::Template::DataFigures => {
            let fg = spec.figures.clone();
            if let (Some(hd), Some(f)) = (g.head, fg.as_ref()) {
                let _ = writeln!(
                    labels,
                    "<div class=\"hd\" data-m=\"label\" id=\"{sid}-hd\" style=\"top:{}px;font-size:{}px\"><em>{}</em> DE CADA {}</div>",
                    n(hd[1]),
                    n(hd[2]),
                    f.highlighted,
                    f.total
                );
            }
            let icon = fg
                .as_ref()
                .map_or("cuerpo", |f| f.icon.as_str())
                .to_string();
            for c in &g.cells {
                if c.on {
                    let _ = writeln!(
                        art,
                        "<circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"none\" stroke=\"var(--ac)\" stroke-width=\"6\"/>",
                        n(c.cx),
                        n(c.cy),
                        n(c.size * 0.5)
                    );
                    icon_svg(cx, &icon, c.cx, c.cy, c.size * 0.9, st.character_art, art);
                } else {
                    let _ = write!(art, "<g opacity=\".3\" style=\"filter:grayscale(1)\">");
                    icon_svg(cx, &icon, c.cx, c.cy, c.size * 0.8, st.character_art, art);
                    let _ = writeln!(art, "</g>");
                }
            }
        }
        ferimenty_domain::Template::CompareSplit => {
            for (i, r) in g.rows.iter().enumerate() {
                let rh = r.rect[3] - r.rect[1];
                let _ = writeln!(
                    art,
                    "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"{}\" fill=\"{}\" opacity=\"{}\"/>",
                    n(r.rect[0]),
                    n(r.rect[1]),
                    n(r.rect[2] - r.rect[0]),
                    n(rh),
                    n(0.03 * rh),
                    if i == 0 { "var(--ac)" } else { "var(--fg)" },
                    if i == 0 { ".16" } else { ".10" }
                );
                if let Some(id) = r.icon_id.as_deref() {
                    let s = 0.13 * w;
                    icon_svg(
                        cx,
                        id,
                        r.text[0] + r.text[2] / 2.0,
                        r.text[1] - rh * 0.28,
                        s,
                        st.character_art,
                        art,
                    );
                }
                let _ = writeln!(
                    labels,
                    "<div class=\"pl\" data-m=\"label\" id=\"{sid}-pl{i}\" style=\"left:{}px;top:{}px;width:{}px;font-size:{}px;text-align:{}\">{}</div>",
                    n(r.text[0]),
                    n(r.text[1] + if r.icon_id.is_some() { rh * 0.12 } else { 0.0 }),
                    n(r.text[2]),
                    n(g.font_px * 1.5),
                    if vert { "left" } else { "center" },
                    esc(&r.label)
                );
            }
            if let Some(v) = g.vs {
                let _ = writeln!(
                    art,
                    "<circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"var(--ac)\" stroke=\"var(--ink)\" stroke-width=\"5\"/>",
                    n(v[0]),
                    n(v[1]),
                    n(v[2])
                );
                let _ = writeln!(
                    labels,
                    "<div class=\"nm\" style=\"left:{}px;top:{}px;font-size:{}px\">VS</div>",
                    n(v[0]),
                    n(v[1]),
                    n(v[2] * 0.95)
                );
            }
        }
        _ => {}
    }
}

/// A qué altura va el suelo dibujado: bajo los pies de alguien o, sin nadie, bajo lo apoyado.
fn floor_line(spec: &SceneSpec, assets: &AssetCatalog, placed: &[Item]) -> Option<f32> {
    let wanted = spec.composition.as_ref().is_some_and(|c| c.floor)
        || composition::grounded_prop(spec, assets).is_some();
    let feet = placed
        .iter()
        .filter(|i| i.is_cast && i.feet > 0.0)
        .map(|i| i.cy + i.feet - 0.03 * i.size)
        .reduce(f32::max);
    let resting = || {
        placed
            .iter()
            .filter(|i| !i.is_cast && spec.cast.is_empty())
            .filter_map(|i| crate::object_art::shadow(spec.props.get(i.idx)?, i))
            .map(|[ground, _]| ground)
            .reduce(f32::max)
    };
    feet.filter(|_| wanted).or_else(resting)
}

/// Compila la spec a un HTML autocontenido. Nunca entra en pánico con specs no validadas: lo que
/// no puede resolver (slot, símbolo o token desconocido) se omite.
pub fn compile_to_html(
    spec: &SceneSpec,
    style: &StyleTokens,
    assets: &AssetCatalog,
) -> CompiledScene {
    compile_to_html_at(spec, style, assets, spec.aspect.size())
}

/// Compila en el tamaño de captura configurado para el proyecto.
pub fn compile_to_html_at(
    spec: &SceneSpec,
    style: &StyleTokens,
    assets: &AssetCatalog,
    size: (u32, u32),
) -> CompiledScene {
    compile_to_html_with_title(spec, style, assets, size, true)
}

/// Permite usar la composición visual sin imprimir su rótulo editorial.
pub fn compile_to_html_with_title(
    spec: &SceneSpec,
    style: &StyleTokens,
    assets: &AssetCatalog,
    (wu, hu): (u32, u32),
    show_title: bool,
) -> CompiledScene {
    let (w, h) = (wu as f32, hu as f32);
    let vert = layout::is_vertical(spec.aspect);
    let base = if vert { w } else { h };
    let tpl = assets.template(spec.template);
    let lay = if vert { &tpl.v } else { &tpl.h };
    let sid = ident(&spec.scene_id);
    let mut cx = Ctx {
        sid: sid.clone(),
        cat: assets,
        need: BTreeSet::new(),
    };

    let bg_tok = if style.bgs.contains_key(&spec.bg.token) {
        spec.bg.token.clone()
    } else {
        style.bgs.keys().next().cloned().unwrap_or_default()
    };
    let bgd = style.bgs.get(&bg_tok);
    let hex = |t: &str, d: &str| style.color(t).unwrap_or(d).to_string();
    let bg = hex(&bg_tok, "#000000");
    let fg = bgd.map_or("#ffffff".into(), |b| hex(&b.text, "#ffffff"));
    let ac = style
        .accent_token(&bg_tok)
        .map_or(fg.clone(), |t| hex(t, &fg));
    let (cb, cf) = bgd.map_or(("#ffd23f".into(), "#1e2026".into()), |b| {
        (hex(&b.chip_bg, "#ffd23f"), hex(&b.chip_fg, "#1e2026"))
    });

    // --- arte
    let placed = composition::place_all(spec, tpl, style, assets, w, h, vert);
    let composed = spec.composition.is_some() && composition::is_composable(spec.template);
    let items = {
        let mut v = placed.clone();
        if composed {
            // el héroe (más grande) delante; los props encima de todo
            v.sort_by(|a, b| {
                a.is_cast
                    .cmp(&b.is_cast)
                    .reverse()
                    .then(a.size.total_cmp(&b.size))
            });
        } else {
            v.sort_by(|a, b| b.size.total_cmp(&a.size));
        }
        v
    };
    let hero_item = {
        let pick = |cast: bool, i: usize| {
            placed
                .iter()
                .copied()
                .find(|t| t.is_cast == cast && t.idx == i)
        };
        match spec.hero.split_once('.') {
            Some(("props", i)) => i.parse().ok().and_then(|i| pick(false, i)),
            Some(("cast", i)) => i.parse().ok().and_then(|i| pick(true, i)),
            _ => None,
        }
        .or_else(|| pick(true, 0))
        .or_else(|| pick(false, 0))
    };
    let mut art = String::new();
    let mut labels = String::new();
    let is_info = composition::is_info(spec.template);
    // Fondo ambiental (contrato v10): ocupa todo el lienzo, por debajo de todo lo demás.
    let staging = spec.composition.as_ref().and_then(|c| c.staging);
    let backdrop = if staging == Some(Staging::StepsIntoDepth) {
        None
    } else if style.character_art == CharacterArt::Pixel {
        Some(
            match spec.bg.scene.as_deref() {
                Some("calle" | "ciudad") => "bg-pixel-pueblo",
                Some("montana") => "bg-pixel-campo",
                Some("bosque") => "bg-pixel-bosque",
                Some("mar-abierto") => "bg-pixel-mar-abierto",
                Some("bajo-agua") => "bg-pixel-bajo-agua",
                Some("espacio") => "bg-pixel-espacio",
                Some("vagon") => "bg-vagon",
                // Al aire libre, sin versión propia, no cae en una habitación.
                Some(
                    "playa" | "desierto" | "nieve" | "selva" | "isla" | "rio" | "volcan" | "granja"
                    | "mercado" | "carretera" | "estadio" | "castillo" | "cubierta-barco"
                    | "puerto" | "feria" | "planeta-rojo" | "luna" | "mar-orilla"
                    | "neutro-exterior" | "noche" | "noche-estrellada" | "amanecer" | "lluvia"
                    | "cancha" | "patio" | "terreno-baldio",
                ) => "bg-pixel-campo",
                Some(_) => "bg-pixel-interior",
                None => "bg-pixel-neutro",
            }
            .to_string(),
        )
    } else {
        spec.bg.scene.as_ref().map(|scene| {
            if scene == "parque" && staging == Some(Staging::Riding) {
                "bg-parque-lateral".to_string()
            } else {
                format!("bg-{scene}")
            }
        })
    };
    let own_floor = backdrop
        .as_deref()
        .and_then(|id| assets.symbol(id))
        .is_some_and(|svg| svg.contains("--bg-suelo"));
    let assisted = spec.art.is_some() && spec.bg.assistance.is_some();
    let hide_titles = spec
        .art
        .as_ref()
        .and_then(|a| a.motion.as_ref())
        .and_then(|m| m.rig.as_ref())
        .is_some_and(|r| r["hide_titles"] == true);
    let mut glow = None;
    let local = spec
        .bg
        .local_png
        .as_deref()
        .filter(|_| assisted || (spec.art.is_none() && !is_info && staging.is_none()))
        .and_then(crate::local_backdrop);
    let environment = local.as_ref().map(|(_, light)| *light).or_else(|| {
        spec.bg
            .assistance
            .as_ref()
            .map(|bg| crate::lighting::Environment::vector(&bg.place))
    });
    if let Some((uri, _)) = &local {
        let _ = writeln!(
            art,
            r#"<image data-local-background="true" href="{uri}" width="{wu}" height="{hu}" preserveAspectRatio="xMidYMid slice"/><rect width="{wu}" height="{hu}" fill="var(--bg)" opacity=".16"/>"#
        );
    } else if let Some(backdrop) = backdrop.filter(|id| assets.symbol(id).is_some()) {
        let _ = writeln!(art, "{}", cx.use_(&backdrop, 0.0, 0.0, w, h));
        if (!is_info || assisted)
            && let Some(scene) = spec.bg.scene.as_deref()
        {
            glow = crate::lighting::ambient(&mut art, scene, style.character_art, w, h);
            if !assisted && style.id == "flat-night" && scene == "bosque" {
                let _ = writeln!(
                    art,
                    r##"<rect width="{wu}" height="{hu}" fill="#071936" opacity=".53"/>"##
                );
            }
            if !assisted
                && scene == "biblioteca"
                && glow.is_some()
                && staging.is_none()
                && !spec.composition.as_ref().is_some_and(|c| c.floor)
            {
                crate::lighting::library_floor(&mut art, &items, w, h);
            }
        }
    }
    if spec.art.is_none() && !is_info {
        let feet = items
            .iter()
            .filter(|i| i.is_cast && i.feet > 0.)
            .map(|i| i.cy + i.feet)
            .reduce(f32::max);
        crate::atmosphere::draw(&mut art, spec, w, h, feet);
    }
    if let Some(light) = &environment {
        if show_title && !hide_titles {
            let _ = write!(
                art,
                r#"<rect width="{wu}" height="{}" fill="url(#{sid}-title-shade)"/>"#,
                n(h * 0.235)
            );
        }
        light.supports(&mut art, &sid, spec, &items, (w, h));
    }
    // Separado del SVG del autor para no alterar sus grupos, pistas ni coordenadas.
    let underlay = assisted.then(|| std::mem::take(&mut art));
    if staging == Some(Staging::Riding)
        && let Some(bike) = placed
            .iter()
            .find(|item| !item.is_cast && spec.props[item.idx].id == "ic-bike")
    {
        let car = placed.iter().find(|item| {
            !item.is_cast
                && matches!(
                    spec.props[item.idx].id.as_str(),
                    "ic-car" | "ic-barrier-block"
                )
        });
        let far = car.map_or(bike.cy + bike.down - 0.17 * h, |car| {
            car.cy + car.down * 0.72
        });
        let near = bike.cy + bike.down;
        let edge = far - 0.014 * h;
        let lane = (far + near) * 0.5;
        if matches!(spec.bg.scene.as_deref(), Some("calle" | "ciudad")) {
            let depth = 0.15 * h;
            let _ = writeln!(
                art,
                "{}",
                cx.use_("street-distant-blocks", 0.0, edge - depth, w, depth)
            );
        }
        if spec.bg.scene.as_deref() == Some("parque") {
            let _ = writeln!(
                art,
                r#"<path d="M0 {}H{}V{}H0Z" fill="var(--tok-beige)" opacity=".86"/><path d="M0 {}H{}M0 {}H{}" stroke="var(--tok-beige-d)" stroke-width="{}" opacity=".55"/>"#,
                n(edge),
                n(w),
                n((near + 0.045 * h).min(h)),
                n(edge),
                n(w),
                n((near + 0.045 * h).min(h)),
                n(w),
                n(0.004 * h)
            );
        } else {
            let _ = writeln!(
                art,
                r#"<rect x="0" y="{}" width="{}" height="{}" fill="var(--tok-gris)"/><rect x="0" y="{}" width="{}" height="{}" fill="var(--ink)" opacity=".25"/><path d="M0 {}H{}" stroke="var(--tok-blanco)" stroke-width="{}" opacity=".7" stroke-dasharray="{} {}"/><path d="M0 {}H{}" stroke="var(--tok-blanco)" stroke-width="{}" opacity=".6"/>"#,
                n(edge),
                n(w),
                n(h - edge),
                n(edge),
                n(w),
                n(h - edge),
                n(lane),
                n(w),
                n(0.003 * h),
                n(0.075 * w),
                n(0.053 * w),
                n(edge),
                n(w),
                n(0.005 * h)
            );
        }
    }
    if staging == Some(Staging::StepsIntoDepth)
        && let Some(actor) = placed.iter().find(|item| item.is_cast)
    {
        let foot = actor.cy + actor.feet;
        let rise = (0.23 * h).min(foot - 0.22 * h).max(0.08 * h);
        let left = (actor.cx + actor.size * 0.22).max(0.30 * w);
        let right = 0.93 * w;
        let center = (left + right) * 0.5;
        let width = right - left;
        let landing = foot - rise;
        let _ = writeln!(
            art,
            r#"<path d="M0 {}L{} {}H{}L{} {}V{}H0Z" fill="var(--tok-beige-d)" opacity=".27"/><path d="M0 {}L{} {}H{}L{} {}" fill="none" stroke="var(--fg)" stroke-width="{}" opacity=".29"/><path d="M0 {}L{} {}H{}L{} {}" fill="none" stroke="var(--fg)" stroke-width="{}" opacity=".18"/>"#,
            n(foot),
            n(center - width * 0.2),
            n(landing),
            n(center + width * 0.2),
            n(w),
            n(foot),
            n(h),
            n(foot),
            n(center - width * 0.2),
            n(landing),
            n(center + width * 0.2),
            n(w),
            n(foot),
            n(0.004 * h),
            n(foot - 0.15 * h),
            n(center - width * 0.2),
            n(landing - 0.09 * h),
            n(center + width * 0.2),
            n(w),
            n(foot - 0.15 * h),
            n(0.003 * h)
        );
        // Dibujar del peldaño lejano al cercano evita que las contrahuellas se tapen.
        for step in (0..7).rev() {
            let t = step as f32 / 7.0;
            let next = (step + 1) as f32 / 7.0;
            let depth = |t: f32| t * (1.6 - 0.6 * t);
            let y = foot - rise * depth(t);
            let y2 = foot - rise * depth(next);
            let a = width * (1.0 - t * 0.63) * 0.5;
            let b = width * (1.0 - next * 0.63) * 0.5;
            let top = y - (y - y2) * 0.49;
            let _ = writeln!(
                art,
                r#"<path d="M{} {}H{}L{} {}H{}Z" fill="var(--tok-beige)"/><path d="M{} {}H{}L{} {}H{}Z" fill="var(--tok-beige-d)"/><path d="M{} {}H{}" stroke="var(--ink)" stroke-width="{}" opacity=".42"/>"#,
                n(center - a),
                n(top),
                n(center + a),
                n(center + b),
                n(y2),
                n(center - b),
                n(center - a),
                n(y),
                n(center + a),
                n(center + a),
                n(top),
                n(center - a),
                n(center - a),
                n(top),
                n(center + a),
                n(0.0025 * h)
            );
        }
    }
    if staging == Some(Staging::Parked)
        && let Some(bike) = placed
            .iter()
            .find(|item| !item.is_cast && spec.props[item.idx].id == "ic-bike")
    {
        let ground = bike.cy + bike.down - 0.008 * h;
        let _ = writeln!(
            art,
            r#"<rect x="0" y="{}" width="{}" height="{}" fill="var(--ink)" opacity=".25"/><path d="M0 {}H{}" stroke="var(--fg)" stroke-width="{}" opacity=".42"/>"#,
            n(ground),
            n(w),
            n(h - ground),
            n(ground),
            n(w),
            n(0.003 * h)
        );
    }
    if let Some(Staging::OnSurface { surface }) = staging
        && let Some(object) = hero_item
    {
        let width = (0.92 * w).min(object.size * 2.15);
        let height = match surface {
            Surface::Roof => (0.48 * h).min(0.83 * width),
            Surface::Wood | Surface::Counter => object.size * 0.96,
        };
        let (id, top) = match surface {
            Surface::Roof => (
                "surface-roof",
                object.cy + object.size * 0.38 - height * 14.0 / 120.0,
            ),
            Surface::Wood => ("surface-wood", object.cy - height / 2.0),
            Surface::Counter => ("surface-counter", object.cy - height / 2.0),
        };
        let _ = writeln!(
            art,
            "{}",
            cx.use_(id, object.cx - width / 2.0, top, width, height)
        );
    }
    // Suelo (contrato v12): banda bajo los pies que usa el espacio inferior.
    // Sin reparto ni fondo, lo apoyado tiene suelo aunque el plano no sea compuesto.
    // El color que nombra la voz pinta el suelo, haya fondo o no.
    if let Some(color) = spec
        .floor_color
        .as_deref()
        // Un fondo con suelo propio ya lo pinta él.
        .filter(|_| !own_floor)
        .and_then(ferimenty_playbook::objects::color_hex)
    {
        let fy = floor_line(spec, assets, &placed).unwrap_or(0.78 * h);
        let _ = writeln!(
            art,
            r#"<rect x="0" y="{}" width="{}" height="{}" fill="{color}" opacity=".9"/>"#,
            n(fy),
            n(w),
            n((h - fy).max(0.0))
        );
    } else if (composed || spec.cast.is_empty() && spec.art.is_none() && !is_info)
        && environment.is_none()
        && let Some(fy) = floor_line(spec, assets, &placed)
    {
        let _ = writeln!(
            art,
            "<rect x=\"0\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"var(--ink)\" opacity=\".18\"/><rect x=\"0\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"var(--fg)\" opacity=\".22\"/>",
            n(fy),
            n(w),
            n((h - fy).max(0.0)),
            n(fy),
            n(w),
            n(0.004 * h)
        );
    }
    if is_info {
        info_art(&mut cx, spec, style, &mut art, &mut labels, (w, h, vert));
    }
    if !is_info && environment.is_none() {
        crate::lighting::shadows(&mut art, spec, style.character_art, &items);
    }
    let floating_fragment = !spec.props.iter().any(|p| p.id == crate::DRAWN_PROP_ID);
    let [fx, fy, fs] = lay.fragment;
    let fragment_position = [fx * w, fy * h, fs * base];
    if floating_fragment && spec.template == ferimenty_domain::Template::SceneVector {
        fragment_svg(&mut cx, spec, fragment_position, &mut art);
    }
    let ropes = if spec.art.is_none() {
        crate::object_art::ropes(spec, &items)
    } else {
        Vec::new()
    };
    for ([from, to], taut) in ropes {
        let sag = if taut {
            (from[1] + to[1]) / 2.0
        } else {
            (from[1].max(to[1]) + 0.02 * h).min(h)
        };
        let _ = writeln!(
            art,
            r##"<path class="rope" d="M{} {} Q{} {} {} {}" fill="none" stroke="#8a6a45" stroke-width="{}" stroke-linecap="round"/>"##,
            n(from[0]),
            n(from[1]),
            n((from[0] + to[0]) / 2.0),
            n(sag),
            n(to[0]),
            n(to[1]),
            n(0.01 * w.min(h))
        );
    }
    for it in &items {
        if it.is_cast {
            if matches!(staging, Some(Staging::StepsIntoDepth | Staging::LookingOut)) {
                cast_from_behind(spec, it, style.character_art, &mut art);
            } else {
                let measure = composed
                    && it.feet > 0.0
                    && !matches!(
                        style.character_art,
                        CharacterArt::Legacy | CharacterArt::Stickman
                    );
                if measure {
                    let crop = if spec
                        .composition
                        .as_ref()
                        .is_some_and(|c| c.shot != ferimenty_domain::ShotScale::General)
                    {
                        r#" data-crop-bottom="true""#
                    } else {
                        ""
                    };
                    let _ = write!(
                        art,
                        r#"<g data-m="actor" id="{sid}-actor-{}"{crop}>"#,
                        it.idx
                    );
                }
                cast_svg(&mut cx, spec, it, style.character_art, &mut art);
                if measure {
                    art.push_str("</g>");
                }
            }
        } else if let Some(p) = spec.props.get(it.idx) {
            // Lo que cuelga lo hace de algo: un cordel desde arriba, fuera del grupo que se balancea.
            if spec.cast.is_empty()
                && spec.art.is_none()
                && ferimenty_playbook::objects::physics(&p.id)
                    .is_some_and(|s| s.apoyo == ferimenty_playbook::objects::Support::Cuelga)
            {
                let _ = writeln!(
                    art,
                    r#"<line x1="{x}" y1="0" x2="{x}" y2="{}" stroke="var(--ink)" stroke-width="{}"/>"#,
                    n(it.cy - it.size * 0.42),
                    n(it.size * 0.025),
                    x = n(it.cx)
                );
            }
            // Lo que venía de la toma anterior empieza puesto.
            let present = if spec.present.contains(&p.id) {
                " data-present"
            } else {
                ""
            };
            // El objeto protagonista (y con quien pueda chocar) queda en un grupo animable.
            let group = spec
                .hero
                .strip_prefix("props.")
                .and_then(|i| i.parse::<usize>().ok())
                .filter(|_| spec.art.is_none())
                // Dos ejemplares que se encuentran reparten los dos grupos entre sí (más abajo).
                .filter(|hero| {
                    !spec.props.get(*hero).is_some_and(|p| {
                        crate::object_art::repeated(p) && p.faces.as_deref() == Some("in")
                    })
                })
                .and_then(|hero| {
                    if it.idx == hero {
                        Some("ferimenty-hero")
                    } else {
                        let marked = |mark: &str| {
                            spec.props
                                .iter()
                                .position(|p| p.faces.as_deref() == Some(mark))
                        };
                        // Con contenido dentro, la pareja es el recipiente y lo que lleva.
                        let inside = marked("inside")
                            .map(|at| if at == hero { at.saturating_sub(1) } else { at });
                        let other = marked("stop")
                            .or(inside)
                            .unwrap_or_else(|| usize::from(hero == 0));
                        (it.idx == other).then_some("ferimenty-other")
                    }
                });
            if let Some(id) = group {
                let _ = write!(
                    art,
                    r#"<g id="{id}" data-box="{} {} {} {} {}"{present}>"#,
                    n(it.cx),
                    n(it.cy),
                    n(it.size),
                    n(w),
                    n(h)
                );
            }
            let held = matches!(
                staging,
                Some(Staging::Handoff | Staging::Presenting | Staging::PickUp)
            ) && matches!(
                style.character_art,
                CharacterArt::Human | CharacterArt::Comic
            ) && it.idx == composition::held_prop(spec);
            let obstacle = !held
                && spec.cast.len() == 1
                && matches!(spec.cast[0].pose.as_str(), "marcha" | "corre" | "entrando")
                // Solo se salta lo que está en el suelo y es bajo: lo demás haría flotar.
                && ferimenty_playbook::objects::sheet(&p.id)
                    .is_none_or(|s| s.apoyo.grounded() && s.alto_m <= 1.2);
            if obstacle {
                let _ = write!(
                    art,
                    r#"<g data-obstacle="{} {} {} {}">"#,
                    n(it.cx),
                    n(it.cy),
                    n(it.hw),
                    n(it.down)
                );
            }
            if held {
                art.push_str(r#"<g data-part="held">"#);
                // Cada cosa se toma por su agarre: el punto de la ficha cae en la mano.
                let grip = ferimenty_playbook::objects::sheet(&p.id).and_then(|s| s.agarre);
                let (dx, dy) = grip
                    .filter(|_| staging == Some(Staging::Presenting))
                    .map_or((0.0, 0.0), |g| {
                        ((0.28 - g.x) * it.size, (0.91 - g.y) * it.size)
                    });
                let _ = write!(art, r#"<g transform="translate({} {})">"#, n(dx), n(dy));
            }
            // Sin grupo propio, envuelto deja de ser una pieza que entra.
            let settled_in =
                !present.is_empty() && group.is_none() && !crate::object_art::repeated(p);
            if settled_in {
                art.push_str("<g data-present>");
            }
            let custom = format!("draw-{}", p.id);
            let symbol = if assets.symbol(&custom).is_some() {
                custom
            } else {
                prop_art(format!("p-{}", p.id))
            };
            let staged_art = match (staging, p.id.as_str()) {
                (Some(Staging::Riding), "ic-bike") => Some(("rider-bike", !spec.cast.is_empty())),
                (Some(Staging::Riding), "ic-car") => Some(("street-car-profile", false)),
                (Some(Staging::Riding), "ic-barrier-block") => Some(("ground-barrier", false)),
                (Some(Staging::Parked), "ic-bike") => Some(("ground-bike", false)),
                (Some(Staging::Parked), "puerta" | "ic-door") => Some(("ground-door", false)),
                _ => None,
            };
            if let Some((art_id, flip)) = staged_art {
                let mut u = cx.use_(
                    art_id,
                    it.cx - it.hw,
                    it.cy - it.up,
                    it.size,
                    it.up + it.down,
                );
                if art_id == "rider-bike"
                    && let Some(look) = spec
                        .composition
                        .as_ref()
                        .and_then(|c| c.rider_look.as_ref())
                {
                    let (skin, coat) = crate::cast_art::rider_colors(look);
                    u = format!(r#"<g style="--rider-skin:{skin};--rider-coat:{coat}">{u}</g>"#);
                }
                if flip {
                    let _ = writeln!(
                        art,
                        r#"<g transform="translate({} 0) scale(-1 1)">{u}</g>"#,
                        n(2.0 * it.cx)
                    );
                } else {
                    let _ = writeln!(art, "{u}");
                }
            } else if let Some((index, def)) = composition::grounded_prop(spec, assets)
                && index == it.idx
            {
                let u = cx.use_(
                    &def.symbol,
                    it.cx - it.hw,
                    it.cy - it.up,
                    it.size,
                    it.up + it.down,
                );
                let _ = writeln!(art, "{u}");
            } else if p.id == crate::DRAWN_PROP_ID {
                fragment_svg(&mut cx, spec, [it.cx, it.cy, it.size], &mut art);
            } else if ferimenty_playbook::objects::is_drawn(&p.id)
                && assets.symbol(&symbol).is_some()
            {
                // Tinte solo sobre los colores que la ficha declara; sin él, el natural.
                let tint = p
                    .tint
                    .as_deref()
                    .and_then(ferimenty_playbook::objects::color_hex)
                    .and_then(|hex| ferimenty_playbook::objects::tint_style(&p.id, hex));
                // Los dos grupos animables son para que dos copias se encuentren; en otro
                // movimiento el grupo entero se mueve junto.
                let animated = spec.art.is_none()
                    && p.faces.as_deref() == Some("in")
                    && spec.hero == format!("props.{}", it.idx)
                    && crate::object_art::repeated(p);
                for (copy, x) in crate::object_art::centers(p, it).into_iter().enumerate() {
                    let group = ["ferimenty-hero", "ferimenty-other"]
                        .get(copy)
                        .filter(|_| animated);
                    if let Some(id) = group {
                        let _ = write!(
                            art,
                            r#"<g id="{id}" data-box="{} {} {} {} {}"{present}>"#,
                            n(x),
                            n(it.cy),
                            n(it.size),
                            n(w),
                            n(h)
                        );
                    }
                    if let Some([ground, radius]) = crate::object_art::shadow(p, it) {
                        let _ = writeln!(
                            art,
                            r#"<ellipse cx="{}" cy="{}" rx="{}" ry="{}" fill="var(--ink)" opacity=".18"/>"#,
                            n(x),
                            n(ground),
                            n(radius),
                            n(radius * 0.14)
                        );
                    }
                    let mut u = cx.use_(
                        &symbol,
                        x - it.size / 2.0,
                        it.cy - it.size / 2.0,
                        it.size,
                        it.size,
                    );
                    if let Some(style) = &tint {
                        u = format!(r#"<g style="{style}">{u}</g>"#);
                    }
                    if crate::object_art::mirrored(p, copy) {
                        u = format!(
                            r#"<g transform="translate({} 0) scale(-1 1)">{u}</g>"#,
                            n(2.0 * x)
                        );
                    }
                    let _ = writeln!(art, "{u}");
                    if group.is_some() {
                        art.push_str("</g>");
                    }
                }
            } else if assets.symbol(&symbol).is_some() {
                let u = cx.use_(
                    &symbol,
                    it.cx - it.size / 2.0,
                    it.cy - it.size / 2.0,
                    it.size,
                    it.size,
                );
                let fill = p.tint.as_deref().and_then(|tone| {
                    if style.colors.contains_key(tone) {
                        Some(format!("var(--tok-{})", ident(tone)))
                    } else {
                        ferimenty_playbook::objects::color_hex(tone).map(str::to_owned)
                    }
                });
                if let Some(fill) = fill {
                    let _ = writeln!(art, r#"<g style="--prop-fill:{fill}">{u}</g>"#);
                } else {
                    let _ = writeln!(art, "{u}");
                }
                if p.id == "ic-file"
                    && let Some(number) = spec.composition.as_ref().and_then(|c| c.note_number)
                {
                    let _ = writeln!(
                        art,
                        r#"<text x="{}" y="{}" text-anchor="middle" font-size="{}" font-family="sans-serif" font-weight="bold" fill="var(--ink)">{number}</text>"#,
                        n(it.cx),
                        n(it.cy + it.size * 0.1),
                        n(it.size * 0.29)
                    );
                }
            }
            if settled_in {
                art.push_str("</g>");
            }
            // Lo que se sostiene lleva además el grupo de su agarre.
            if held {
                art.push_str("</g>");
            }
            if held || obstacle {
                art.push_str("</g>");
            }
            if group.is_some() {
                art.push_str("</g>");
            }
        }
        if tpl.has_deco("labels") && !spec.hide_labels {
            let name = if it.is_cast {
                spec.cast
                    .get(it.idx)
                    .and_then(|c| assets.cast.get(&c.id))
                    .map(|c| c.label.clone())
            } else {
                spec.props
                    .get(it.idx)
                    .and_then(|p| assets.props.get(&p.id))
                    .map(|p| p.label.clone())
            };
            if let Some(l) = name {
                let _ = writeln!(
                    labels,
                    "<div class=\"lb\" data-m=\"label\" id=\"{sid}-lb{}{}\" style=\"left:{}px;top:{}px\">{}</div>",
                    if it.is_cast { "c" } else { "p" },
                    it.idx,
                    n(it.cx),
                    n(it.cy + it.half() + 0.01 * h),
                    esc(&l)
                );
            }
        }
    }
    if staging == Some(Staging::Embrace) && spec.cast.len() == 2 {
        for actor in items.iter().filter(|it| it.is_cast) {
            let side = if actor.idx == 0 { 1.0 } else { -1.0 };
            let _ = write!(
                art,
                r#"<g data-contact="embrace" data-owner="{}" transform="translate({} {}) scale({} {})">"#,
                actor.idx,
                n(actor.cx),
                n(actor.cy),
                n(side * actor.size / 100.),
                n(actor.size / 100.)
            );
            crate::cast_art::embrace(
                &mut art,
                &spec.cast[actor.idx],
                style.character_art == CharacterArt::Comic,
                actor.idx == 0,
            );
            art.push_str("</g>");
        }
    }
    if let Some(c) = hero_item {
        for (i, m) in spec.marks.iter().enumerate() {
            let Some(d) = assets.marks.get(m) else {
                continue;
            };
            let flip = (spec.seed >> i) & 1 == 1;
            let s = d.size * c.size;
            let dx = if flip { -d.dx } else { d.dx } * c.size;
            let (mx, my) = (c.cx + dx - s / 2.0, c.cy + d.dy * c.size - s / 2.0);
            let u = cx.use_(&format!("m-{m}"), mx, my, s, s);
            if flip {
                let _ = writeln!(
                    art,
                    "<g transform=\"translate({} 0) scale(-1 1)\">{}</g>",
                    n(2.0 * (mx + s / 2.0)),
                    u
                );
            } else {
                let _ = writeln!(art, "{u}");
            }
        }
    }
    if floating_fragment && spec.template != ferimenty_domain::Template::SceneVector {
        fragment_svg(&mut cx, spec, fragment_position, &mut art);
    }

    // --- texto
    let tl = layout::layout_title(&spec.title.text, w, h, vert, style, &lay.title);
    let accent = spec
        .title
        .accent_word
        .as_deref()
        .unwrap_or("")
        .to_uppercase();
    let lines: String = tl
        .lines
        .iter()
        .map(|l| {
            let inner = l
                .split(' ')
                .map(|wd| {
                    if !accent.is_empty()
                        && wd.trim_matches(|c: char| !c.is_alphanumeric()) == accent
                    {
                        format!("<em>{}</em>", esc(wd))
                    } else {
                        esc(wd)
                    }
                })
                .collect::<Vec<_>>()
                .join(" ");
            format!("<span>{inner}</span>")
        })
        .collect();
    let chip = spec.chip.as_deref().filter(|c| !c.trim().is_empty());
    let ui_px = ((if vert { 0.024 } else { 0.04 }) * h).round();
    let chip_px = ui_px;

    // --- ensamblado
    let mut css = String::new();
    let toks: String = style
        .colors
        .iter()
        .map(|(k, v)| format!("--tok-{k}:{v};"))
        .collect();
    // Los fondos que lo admiten toman de aquí el cielo y el suelo que nombra la voz.
    let surfaces: String = [("cielo", &spec.sky_color), ("suelo", &spec.floor_color)]
        .iter()
        .filter_map(|(name, color)| {
            let hex = ferimenty_playbook::objects::color_hex(color.as_deref()?)?;
            Some(format!("--bg-{name}:{hex};"))
        })
        .collect();
    let _ = writeln!(
        css,
        ":root{{--ink:{};{toks}{surfaces}--bg:{bg};--fg:{fg};--ac:{ac};--cb:{cb};--cf:{cf}}}",
        style.color("ink").unwrap_or("#1e2026")
    );
    let _ = writeln!(
        css,
        "*{{margin:0;padding:0;box-sizing:border-box}}html,body{{width:{wu}px;height:{hu}px;overflow:hidden;background:var(--bg)}}"
    );
    let _ = writeln!(
        css,
        "#{sid}-root{{position:relative;width:{wu}px;height:{hu}px;overflow:hidden;background:var(--bg);color:var(--fg);font-family:{};font-synthesis:none}}",
        style.display_font()
    );
    let _ = writeln!(
        css,
        ".vig{{position:absolute;inset:0;background:radial-gradient(ellipse at 50% 45%,transparent 55%,rgba(0,0,0,{}) 100%)}}",
        n(f32::from(spec.bg.vignette.min(3)) * 0.12)
    );
    let _ = writeln!(
        css,
        ".art{{position:absolute;left:0;top:0}}.t,.c,.lb{{position:absolute;text-align:center;text-transform:uppercase;font-weight:700}}"
    );
    let _ = writeln!(
        css,
        ".t{{left:0;width:{wu}px;letter-spacing:.01em}}.t span{{display:block;white-space:nowrap}}.t em{{font-style:normal;color:var(--ac)}}"
    );
    let _ = writeln!(
        css,
        ".c{{left:0;width:{wu}px;font-size:{}px;transform:translateY(-50%)}}.c span{{display:inline-block;padding:.12em .7em;border-radius:99px;background:var(--cb);color:var(--cf);letter-spacing:.04em}}",
        n(chip_px)
    );
    let _ = writeln!(
        css,
        ".lb{{width:{}px;margin-left:-{}px;font-size:{}px;line-height:1}}.q{{position:absolute;left:0;width:{wu}px;text-align:center;font-size:{}px;line-height:1;color:var(--ac)}}",
        n(0.3 * base),
        n(0.15 * base),
        n(ui_px),
        n((0.22 * h).round())
    );
    let _ = writeln!(
        css,
        ".pl{{position:absolute;font-weight:700;text-transform:uppercase;line-height:1.02;transform:translateY(-50%);color:var(--fg)}}.nm{{position:absolute;font-weight:700;line-height:1;color:var(--ink);transform:translate(-50%,-50%)}}.hd{{position:absolute;left:0;width:{wu}px;text-align:center;font-weight:700;text-transform:uppercase;line-height:1;transform:translateY(-50%);color:var(--fg)}}.hd em{{font-style:normal;color:var(--ac)}}"
    );
    if let Some(color) = glow
        && spec.art.is_none()
    {
        let _ = writeln!(
            css,
            ".art{{background:radial-gradient(ellipse 72% 65% at 19% 27%,{color}52,transparent)}}"
        );
    }
    if environment.is_some() {
        let selector = if assisted { ".art" } else { "[data-m=actor]" };
        let _ = writeln!(css, "#{sid}-root {selector}{{filter:url(#{sid}-bounce)}}");
    }
    let extra_icons: Vec<&str> = spec
        .figures
        .iter()
        .map(|f| f.icon.as_str())
        .chain(spec.panels.iter().filter_map(|p| p.icon.as_deref()))
        .collect();
    for id in spec
        .cast
        .iter()
        .map(|c| c.id.as_str())
        .chain(extra_icons)
        .collect::<BTreeSet<_>>()
    {
        if let Some(c) = assets.cast.get(id) {
            let _ = writeln!(
                css,
                ".k-{}{{--skin:var(--tok-{});--skin-d:var(--tok-{}-d)}}",
                ident(id),
                c.skin,
                c.skin
            );
        }
    }

    if spec.art.is_none()
        && let Some(angle) = spec.elevation
    {
        let degrees = if angle == ferimenty_domain::ViewAngle::High {
            -15
        } else {
            15
        };
        let distance = h * 4.;
        let _ = write!(
            css,
            ".art{{transform-origin:50% 50%;transform:perspective({distance}px) rotateX({degrees}deg) scale(1.075)}}"
        );
    }
    let mut html = String::new();
    let mut policy = csp::scene_meta(&[csp::script_hash_source(SCRIPT)]);
    if local.is_some()
        || spec
            .art
            .as_ref()
            .is_some_and(|a| a.svg.contains("href=\"data:image/png;base64,"))
    {
        policy = policy.replace("img-src 'none'", "img-src data:");
    }
    let _ = writeln!(
        html,
        "<!doctype html>\n<html lang=\"es\"><head><meta charset=\"utf-8\">{}<title>{}</title>",
        policy,
        esc(&spec.scene_id)
    );
    let _ = writeln!(
        html,
        "<meta name=\"generator\" content=\"{}\">\n<style>\n{css}</style></head><body>",
        crate::COMPILER_VERSION
    );
    let _ = writeln!(
        html,
        "<svg width=\"0\" height=\"0\" style=\"position:absolute\" aria-hidden=\"true\"><defs>"
    );
    if let Some(light) = &environment {
        light.defs(&mut html, &sid);
    }
    for dom in &cx.need {
        if let Some(sym) = assets.symbol(dom) {
            let mut one: String = sym.lines().map(str::trim).collect();
            // Degradados y recortes internos: únicos cuando dos escenas comparten documento.
            if let Some(object) = dom
                .strip_prefix("p-")
                .filter(|id| ferimenty_playbook::objects::is_drawn(id))
            {
                one = one.replace(&format!("{object}--"), &format!("{sid}-{object}--"));
            }
            let _ = writeln!(
                html,
                "{}",
                one.replacen(&format!("id=\"{dom}\""), &format!("id=\"{sid}-{dom}\""), 1)
            );
        }
    }
    let _ = writeln!(
        html,
        "</defs></svg>\n<div id=\"{sid}-root\" data-template=\"{}\" data-aspect=\"{}\">",
        esc(&serde_json::to_value(spec.template)
            .ok()
            .and_then(|v| v.as_str().map(String::from))
            .unwrap_or_default()),
        spec.aspect.ratio()
    );
    let _ = writeln!(html, "<div class=\"vig\"></div>");
    if tpl.has_deco("quote") {
        let _ = writeln!(
            html,
            "<div class=\"q\" style=\"top:{}px\">&ldquo;</div>",
            n(0.115 * h)
        );
    }
    if let Some(drawn) = &spec.art {
        if let Some(layer) = underlay {
            let _ = writeln!(
                html,
                r#"<svg data-assisted-background="true" style="position:absolute;inset:0" width="{wu}" height="{hu}" viewBox="0 0 {wu} {hu}">{layer}</svg>"#
            );
        }
        // Escena completa de una IA de pago: sustituye al arte de la plantilla (el SVG ya viene saneado).
        let _ = writeln!(
            html,
            "<svg class=\"art\" id=\"{sid}-art\" width=\"{wu}\" height=\"{hu}\" viewBox=\"{}\" preserveAspectRatio=\"xMidYMid slice\">{}</svg>",
            drawn.viewbox, drawn.svg
        );
    } else {
        let _ = writeln!(
            html,
            "<svg class=\"art\" id=\"{sid}-art\" width=\"{wu}\" height=\"{hu}\" viewBox=\"0 0 {wu} {hu}\">\n{art}</svg>"
        );
    }
    if let Some(marker) = spec.resolution.as_ref().and_then(|resolution| {
        (resolution.resolved_by == ferimenty_domain::ResolvedBy::Placeholder)
            .then_some(resolution.placeholder.as_ref())
            .flatten()
    }) {
        let width = (0.78 * w).min(1.25 * h);
        let _ = writeln!(
            html,
            r#"<section id="{sid}-placeholder" data-m="subject" style="position:absolute;left:{left}px;top:{top}px;width:{width}px;height:{height}px;border:3px dashed var(--fg);border-radius:{corner}px;display:flex;flex-direction:column;align-items:center;justify-content:center;text-align:center;padding:6%;color:var(--fg);font-family:system-ui,sans-serif;overflow-wrap:anywhere"><strong style="max-width:100%;font-size:{name_size}px;line-height:1.12">{name}</strong><p style="margin-top:.8em;font-size:{note_size}px;line-height:1.18">Ilustración pendiente</p></section>"#,
            left = n((w - width) * 0.5),
            top = n(h * 0.26),
            width = n(width),
            height = n(h * 0.48),
            corner = n(h * 0.026),
            name_size = n((h * 0.060).min(width * 0.085)),
            note_size = n((h * 0.024).min(width * 0.04)),
            name = esc(&marker.subject),
        );
    }
    if !hide_titles && !labels.is_empty() {
        html.push_str(&labels);
    }
    if show_title
        && !hide_titles
        && spec
            .resolution
            .as_ref()
            .is_none_or(|r| r.resolved_by != ferimenty_domain::ResolvedBy::Placeholder)
    {
        let _ = writeln!(
            html,
            "<div class=\"t\" id=\"{sid}-title\" data-m=\"title\" style=\"top:{}px;font-size:{}px;line-height:{:.2}\">{lines}</div>",
            n(lay.title.y * h),
            n(tl.size_px),
            style.title.line_h
        );
    }
    if !hide_titles && let Some(c) = chip {
        let _ = writeln!(
            html,
            "<div class=\"c\" id=\"{sid}-chip\" data-m=\"chip\" style=\"top:{}px\"><span>{}</span></div>",
            n(lay.chip_y * h),
            esc(c)
        );
    }
    let _ = writeln!(html, "</div>\n<script>{SCRIPT}</script>\n</body></html>");

    CompiledScene {
        html,
        root_id: format!("{sid}-root"),
        expected_size: (wu, hu),
        metrics_script_present: true,
    }
}
