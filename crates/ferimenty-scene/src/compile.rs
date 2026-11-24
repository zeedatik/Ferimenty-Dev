//! `compile_to_html`: spec -> HTML estático determinista (<= 150 líneas). Sin red ni animaciones;
//! el único script es una constante que expone métricas del DOM (`window.__scene`).

use crate::layout::{self, Item};
use crate::svg::sanitize_svg;
use ferimenty_domain::SceneSpec;
use ferimenty_playbook::{AssetCatalog, StyleTokens};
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

const SCRIPT: &str = "window.__scene={ready:document.fonts.ready.then(()=>true),metrics:()=>[...document.querySelectorAll('[data-m]')].map(e=>{const r=e.getBoundingClientRect();return{id:e.id,kind:e.dataset.m,x:r.x,y:r.y,w:r.width,h:r.height,sw:e.scrollWidth,cw:e.clientWidth}})};";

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
            self.href(dom),
            n(x),
            n(y),
            n(w),
            n(h)
        )
    }
}

fn cast_svg(cx: &mut Ctx, spec: &SceneSpec, it: &Item, out: &mut String) {
    let c = &spec.cast[it.idx];
    let s = it.size;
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
    let sh = cx.use_(
        "sh",
        it.cx - 0.45 * s * shadow,
        it.cy + 0.42 * s - 0.45 * s,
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
    if !arms.is_empty() {
        out.push_str(&cx.use_(&arms, h, h, s, s));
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

fn fragment_svg(
    cx: &mut Ctx,
    spec: &SceneSpec,
    g: [f32; 3],
    w: f32,
    h: f32,
    base: f32,
    out: &mut String,
) {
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
                need.push(dom.clone());
                format!("href=\"#{sid}-{dom}\"")
            } else {
                "href=\"#\"".to_string()
            }
        })
        .into_owned();
    cx.need.extend(need);
    let s = g[2] * base;
    let _ = writeln!(
        out,
        "<svg x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" viewBox=\"{}\" overflow=\"hidden\" data-fragment=\"{}\">{body}</svg>",
        n(g[0] * w - s / 2.0),
        n(g[1] * h - s / 2.0),
        n(s),
        n(s),
        esc(&f.viewbox),
        esc(&f.slot)
    );
}

fn burst(cx: f32, cy: f32, r: f32) -> String {
    let mut d = String::new();
    for i in 0..12 {
        let (a, b) = (f64::from(i) * 30.0, f64::from(i) * 30.0 + 11.0);
        let p = |deg: f64| {
            (
                f64::from(cx) + f64::from(r) * deg.to_radians().cos(),
                f64::from(cy) + f64::from(r) * deg.to_radians().sin(),
            )
        };
        let (p1, p2) = (p(a), p(b));
        let _ = write!(
            d,
            "M{} {}L{} {}L{} {}Z",
            n(cx),
            n(cy),
            n(p1.0 as f32),
            n(p1.1 as f32),
            n(p2.0 as f32),
            n(p2.1 as f32)
        );
    }
    d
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
    (wu, hu): (u32, u32),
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
    let items = {
        let mut v = layout::place(spec, lay, w, h, vert);
        v.sort_by(|a, b| b.size.total_cmp(&a.size));
        v
    };
    let hero_item = {
        let pick = |cast: bool, i: usize| {
            layout::place(spec, lay, w, h, vert)
                .into_iter()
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
    // Fondo ambiental (contrato v10): ocupa todo el lienzo, por debajo de todo lo demás.
    if let Some(scene) = spec.bg.scene.as_deref()
        && assets.symbol(&format!("bg-{scene}")).is_some()
    {
        let _ = writeln!(art, "{}", cx.use_(&format!("bg-{scene}"), 0.0, 0.0, w, h));
    }
    if tpl.has_deco("burst")
        && let Some(c) = hero_item
    {
        let _ = writeln!(
            art,
            "<path d=\"{}\" fill=\"var(--ac)\" opacity=\".14\"/>",
            burst(c.cx, c.cy, w.max(h))
        );
    }
    if tpl.has_deco("thought")
        && let Some(g) = lay.deco_geo
    {
        let s = g[2] * base;
        let u = cx.use_("p-burbuja", g[0] * w - s / 2.0, g[1] * h - s / 2.0, s, s);
        let _ = writeln!(art, "{u}");
    }
    if spec.template == ferimenty_domain::Template::SceneVector {
        fragment_svg(&mut cx, spec, lay.fragment, w, h, base, &mut art);
    }
    let mut labels = String::new();
    for it in &items {
        if it.is_cast {
            cast_svg(&mut cx, spec, it, &mut art);
        } else if let Some(p) = spec.props.get(it.idx)
            && assets.symbol(&format!("p-{}", p.id)).is_some()
        {
            let u = cx.use_(
                &format!("p-{}", p.id),
                it.cx - it.size / 2.0,
                it.cy - it.size / 2.0,
                it.size,
                it.size,
            );
            let _ = writeln!(art, "{u}");
        }
        if tpl.has_deco("labels") {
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
    if spec.template != ferimenty_domain::Template::SceneVector {
        fragment_svg(&mut cx, spec, lay.fragment, w, h, base, &mut art);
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
    let _ = writeln!(
        css,
        ":root{{--ink:{};{toks}--bg:{bg};--fg:{fg};--ac:{ac};--cb:{cb};--cf:{cf}}}",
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
    for id in spec
        .cast
        .iter()
        .map(|c| c.id.as_str())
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

    let mut html = String::new();
    let _ = writeln!(
        html,
        "<!doctype html>\n<html lang=\"es\"><head><meta charset=\"utf-8\"><title>{}</title>",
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
    for dom in &cx.need {
        if let Some(sym) = assets.symbol(dom) {
            let one: String = sym.lines().map(str::trim).collect();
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
    let _ = writeln!(
        html,
        "<svg class=\"art\" id=\"{sid}-art\" width=\"{wu}\" height=\"{hu}\" viewBox=\"0 0 {wu} {hu}\">\n{art}</svg>"
    );
    if !labels.is_empty() {
        html.push_str(&labels);
    }
    let _ = writeln!(
        html,
        "<div class=\"t\" id=\"{sid}-title\" data-m=\"title\" style=\"top:{}px;font-size:{}px;line-height:{:.2}\">{lines}</div>",
        n(lay.title.y * h),
        n(tl.size_px),
        style.title.line_h
    );
    if let Some(c) = chip {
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
