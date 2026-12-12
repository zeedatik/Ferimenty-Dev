//! Sanitizador estricto de fragmentos SVG (nivel 2, docs/02 §6.3). Lista blanca de etiquetas y
//! atributos; todo lo demás se rechaza con `fragment_rejected`. Devuelve el SVG normalizado
//! (atributos ordenados, comillas dobles, sin el `<svg>` exterior).

use ferimenty_domain::ValidationIssue;
use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};
use regex::Regex;
use std::sync::OnceLock;

pub const MAX_BYTES: usize = 16 * 1024;
pub const MAX_NODES: usize = 40;
/// Escena completa de una IA de pago (`submit_scene_art`): mucho más espacio que un fragmento.
pub const ART_MAX_BYTES: usize = 96 * 1024;
pub const ART_MAX_NODES: usize = 600;
/// Menos elementos que esto no es una escena completa (se cuentan DESPUÉS de expandir las piezas reutilizables).
pub const ART_MIN_NODES: usize = 30;
/// Biblioteca de piezas reutilizables de un proyecto (`define_art_assets`).
pub const ASSETS_MAX_BYTES: usize = 200 * 1024;
pub const ASSETS_MAX_NODES: usize = 1500;
/// Una escena ya expandida con las piezas que usa (lo que se guarda y se dibuja).
pub const EXPANDED_MAX_BYTES: usize = 480 * 1024;
pub const EXPANDED_MAX_NODES: usize = 4000;

/// Qué se está validando: un fragmento pequeño de un solo sujeto, la escena completa, la biblioteca de piezas o la
/// escena ya guardada (con sus piezas expandidas).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Profile {
    Fragment,
    Art,
    Assets,
    ArtStored,
}

impl Profile {
    /// Admite el vocabulario ampliado (hex, clipPath, mask…).
    fn rich(self) -> bool {
        self != Profile::Fragment
    }
}
const SVG_NS: &str = "http://www.w3.org/2000/svg";
const TAGS: &[&str] = &[
    "svg",
    "g",
    "path",
    "circle",
    "ellipse",
    "rect",
    "line",
    "polyline",
    "polygon",
    "use",
    "defs",
    "linearGradient",
    "radialGradient",
    "stop",
];
/// Elementos que además admite la escena completa.
const ART_TAGS: &[&str] = &["clipPath", "mask"];
const NUMERIC: &[&str] = &[
    "x",
    "y",
    "x1",
    "y1",
    "x2",
    "y2",
    "cx",
    "cy",
    "r",
    "rx",
    "ry",
    "fx",
    "fy",
    "width",
    "height",
    "stroke-width",
    "opacity",
    "fill-opacity",
    "stroke-opacity",
    "stop-opacity",
    "offset",
    "stroke-miterlimit",
    "stroke-dashoffset",
];

struct Res {
    num: Regex,
    list: Regex,
    color: Regex,
    id: Regex,
    href: Regex,
    word: Regex,
    viewbox: Regex,
    hex: Regex,
    url: Regex,
}

fn res() -> &'static Res {
    static R: OnceLock<Res> = OnceLock::new();
    R.get_or_init(|| {
        let r = |s: &str| Regex::new(s).expect("regex");
        Res {
            num: r(r"^-?([0-9]+\.?[0-9]*|\.[0-9]+)(%|px)?$"),
            list: r(r"^[0-9eE.,\s+-]*$"),
            color: r(
                r"^(none|currentColor|var\(--[a-z][a-z0-9-]*\)|url\(#[A-Za-z][A-Za-z0-9_-]*\))$",
            ),
            id: r(r"^[A-Za-z][A-Za-z0-9_-]*$"),
            href: r(r"^#[A-Za-z][A-Za-z0-9_-]*$"),
            word: r(r"[A-Za-z]+"),
            viewbox: r(r"^[0-9]+ [0-9]+ [0-9]+ [0-9]+$"),
            hex: r(r"^#([0-9a-fA-F]{3}|[0-9a-fA-F]{4}|[0-9a-fA-F]{6}|[0-9a-fA-F]{8})$"),
            url: r(r"^url\(#[A-Za-z][A-Za-z0-9_-]*\)$"),
        }
    })
}

fn path_re() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| Regex::new(r"^[MmLlHhVvCcSsQqTtAaZz0-9eE.,\s+-]*$").expect("regex"))
}

fn issue(msg: impl Into<String>, hint: &str) -> ValidationIssue {
    ValidationIssue {
        code: "fragment_rejected".into(),
        path: "/fragment/svg".into(),
        message: msg.into(),
        hint: Some(hint.into()),
        fix: None,
    }
}

const HINT: &str = "rehacer el fragmento solo con <use href=\"#simbolo\"> y formas basicas (g path circle ellipse rect line polyline polygon), colores var(--tok-*)";

fn check_attr(
    tag: &str,
    name: &str,
    val: &str,
    depth0: bool,
    profile: Profile,
) -> Result<(), String> {
    let r = res();
    if name.starts_with("on") {
        return Err(format!("manejador de eventos `{name}` no permitido"));
    }
    let ok = match name {
        n if NUMERIC.contains(&n) => r.num.is_match(val),
        "d" => path_re().is_match(val),
        "points" | "stroke-dasharray" => r.list.is_match(val),
        "transform" => {
            r.word.find_iter(val).all(|m| {
                matches!(
                    m.as_str(),
                    "translate" | "rotate" | "scale" | "skewX" | "skewY" | "matrix" | "e" | "E"
                )
            }) && val
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || " .,()+-".contains(c))
        }
        "fill" | "stroke" | "stop-color" => {
            r.color.is_match(val) || (profile.rich() && r.hex.is_match(val))
        }
        "clip-path" | "mask" if profile.rich() => r.url.is_match(val),
        "class" if profile.rich() => val == "k-art",
        "gradientTransform" if profile.rich() => {
            check_attr(tag, "transform", val, depth0, profile)?;
            true
        }
        "stroke-linecap" => matches!(val, "butt" | "round" | "square"),
        "stroke-linejoin" => matches!(val, "miter" | "round" | "bevel"),
        "fill-rule" => matches!(val, "nonzero" | "evenodd"),
        "gradientUnits" => matches!(val, "userSpaceOnUse" | "objectBoundingBox"),
        "id" => r.id.is_match(val),
        "href" | "xlink:href" => {
            if tag != "use" {
                return Err(format!("`{name}` solo se permite en <use>"));
            }
            if !r.href.is_match(val) {
                return Err(format!(
                    "href externo o no local `{val}`: solo `#id` interno"
                ));
            }
            true
        }
        "viewBox" if depth0 => r.viewbox.is_match(val),
        "xmlns" if depth0 => val == SVG_NS,
        "style" => {
            return Err(
                "el atributo `style` no esta permitido (usa atributos de presentacion)".into(),
            );
        }
        _ => return Err(format!("atributo `{name}` no permitido en <{tag}>")),
    };
    if ok {
        Ok(())
    } else {
        Err(format!("valor no permitido en `{name}`: `{val}`"))
    }
}

fn push_start(
    e: &BytesStart<'_>,
    depth: usize,
    profile: Profile,
    out: &mut String,
    nodes: &mut usize,
    errs: &mut Vec<ValidationIssue>,
    empty: bool,
) {
    let depth0 = depth == 0;
    let tag = e.name().as_ref().to_string();
    if !TAGS.contains(&tag.as_str()) && !(profile.rich() && ART_TAGS.contains(&tag.as_str())) {
        errs.push(issue(format!("etiqueta <{tag}> no permitida"), HINT));
        return;
    }
    let mut attrs: Vec<(String, String)> = Vec::new();
    for a in e.attributes() {
        match a {
            Ok(a) => {
                let k = a.key.as_ref().to_string();
                let v = a.value.to_string();
                match check_attr(&tag, &k, &v, depth0, profile) {
                    Ok(()) => attrs.push((k.replace("xlink:", ""), v)),
                    Err(m) => errs.push(issue(m, HINT)),
                }
            }
            Err(e) => errs.push(issue(format!("atributo mal formado: {e}"), HINT)),
        }
    }
    if depth0 {
        return;
    }
    *nodes += 1;
    attrs.retain(|(k, _)| k != "xmlns");
    // Escena completa: cada grupo de primer nivel es un «actor» que el motor anima al entrar.
    if matches!(profile, Profile::Art | Profile::ArtStored) && depth == 1 && tag == "g" {
        attrs.retain(|(k, _)| k != "class");
        attrs.push(("class".into(), "k-art".into()));
    }
    attrs.sort();
    out.push('<');
    out.push_str(&tag);
    for (k, v) in attrs {
        out.push_str(&format!(" {k}=\"{v}\""));
    }
    out.push_str(if empty { "/>" } else { ">" });
}

/// Elementos SVG admitidos en un fragmento (para decírselo a quien lo dibuja).
pub fn allowed_tags() -> &'static [&'static str] {
    TAGS
}

/// Valida y normaliza un fragmento SVG. Acepta el contenido interno o un `<svg>...</svg>` completo.
pub fn sanitize_svg(svg: &str) -> Result<String, Vec<ValidationIssue>> {
    sanitize(svg, Profile::Fragment)
}

/// Escena completa dibujada por una IA de pago: el `viewBox` y el contenido saneado.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CleanArt {
    pub viewbox: String,
    pub svg: String,
}

/// Valida y normaliza una escena completa. Exige un `<svg viewBox="0 0 W H">` con la proporción
/// del lienzo (`canvas`, tolerancia del 3 %). Los grupos de primer nivel se animan como actores.
pub fn sanitize_art(svg: &str, canvas: (u32, u32)) -> Result<CleanArt, Vec<ValidationIssue>> {
    sanitize_art_in(svg, canvas, Profile::Art)
}

/// Lo mismo para una escena ya guardada, con sus piezas expandidas (límites mayores).
pub fn sanitize_art_stored(
    svg: &str,
    canvas: (u32, u32),
) -> Result<CleanArt, Vec<ValidationIssue>> {
    sanitize_art_in(svg, canvas, Profile::ArtStored)
}

/// Biblioteca de piezas reutilizables: SVG con `<defs>` (o grupos sueltos) cuyos elementos llevan `id`.
pub fn sanitize_assets(svg: &str) -> Result<String, Vec<ValidationIssue>> {
    sanitize(svg, Profile::Assets)
}

/// Cantidad de elementos de un SVG ya saneado.
pub fn count_nodes(clean: &str) -> usize {
    clean.matches('<').count() - clean.matches("</").count()
}

fn sanitize_art_in(
    svg: &str,
    canvas: (u32, u32),
    profile: Profile,
) -> Result<CleanArt, Vec<ValidationIssue>> {
    let fail = |m: String| {
        vec![ValidationIssue {
            code: "art_rejected".into(),
            path: "/svg".into(),
            message: m,
            hint: Some(format!(
                "entrega <svg viewBox=\"0 0 {} {}\"> (la proporción del lienzo) con formas básicas, hex o var(--tok-*)",
                canvas.0, canvas.1
            )),
            fix: None,
        }]
    };
    let trimmed = svg.trim();
    let Some(open) = trimmed.strip_prefix("<svg") else {
        return Err(fail(
            "la escena debe empezar con <svg viewBox=\"0 0 ancho alto\">".into(),
        ));
    };
    let tag_end = open.find('>').unwrap_or(0);
    let head = &open[..tag_end];
    let vb = head
        .split("viewBox=\"")
        .nth(1)
        .and_then(|r| r.split('"').next())
        .filter(|v| res().viewbox.is_match(v))
        .map(str::to_owned);
    let Some(vb) = vb else {
        return Err(fail("falta viewBox=\"0 0 ancho alto\" en el <svg>".into()));
    };
    let nums: Vec<f64> = vb.split(' ').filter_map(|x| x.parse().ok()).collect();
    if nums.len() != 4 || nums[2] <= 0.0 || nums[3] <= 0.0 || nums[0] != 0.0 || nums[1] != 0.0 {
        return Err(fail(format!(
            "viewBox `{vb}` no válido: usa `0 0 ancho alto`"
        )));
    }
    let want = f64::from(canvas.0) / f64::from(canvas.1);
    let got = nums[2] / nums[3];
    if (got / want - 1.0).abs() > 0.03 {
        return Err(fail(format!(
            "el viewBox `{vb}` no tiene la proporción del lienzo ({}:{})",
            canvas.0, canvas.1
        )));
    }
    let clean = sanitize(svg, profile)?;
    Ok(CleanArt {
        viewbox: vb,
        svg: clean,
    })
}

/// Máximo de pistas de movimiento por escena y de fotogramas clave por pista.
pub const MOTION_MAX_TRACKS: usize = 40;
pub const MOTION_MAX_KEYS: usize = 16;

/// Valida las pistas de movimiento contra el dibujo ya saneado: cada `target` debe ser un `id` del SVG y los
/// números deben ser razonables (una pista no puede mandar una pieza a un millón de píxeles).
pub fn check_art_motion(
    art_svg: &str,
    viewbox: &str,
    motion: &ferimenty_domain::ArtMotion,
) -> Result<(), Vec<ValidationIssue>> {
    let fail = |path: String, m: String, hint: &str| ValidationIssue {
        code: "motion_rejected".into(),
        path,
        message: m,
        hint: Some(hint.into()),
        fix: None,
    };
    let mut errs = Vec::new();
    if motion.tracks.len() > MOTION_MAX_TRACKS {
        errs.push(fail(
            "/motion/tracks".into(),
            format!(
                "{} pistas (máximo {MOTION_MAX_TRACKS})",
                motion.tracks.len()
            ),
            "agrupa piezas que se mueven igual dentro de un mismo <g id> y anima el grupo",
        ));
    }
    let width: f64 = viewbox
        .split(' ')
        .nth(2)
        .and_then(|w| w.parse().ok())
        .unwrap_or(1600.0);
    let limit = (width * 3.0) as f32;
    let ids: std::collections::BTreeSet<&str> = art_svg
        .split("id=\"")
        .skip(1)
        .filter_map(|rest| rest.split('"').next())
        .collect();
    for (i, track) in motion.tracks.iter().enumerate() {
        let at = |what: &str| format!("/motion/tracks/{i}/{what}");
        if !ids.contains(track.target.as_str()) {
            errs.push(fail(
                at("target"),
                format!(
                    "el dibujo no tiene ningún elemento con id `{}`",
                    track.target
                ),
                "ponle `id` al <g> o a la forma que quieres mover y usa ese mismo id como target",
            ));
        }
        if track.keys.len() < 2 || track.keys.len() > MOTION_MAX_KEYS {
            errs.push(fail(
                at("keys"),
                format!(
                    "{} fotogramas clave (de 2 a {MOTION_MAX_KEYS})",
                    track.keys.len()
                ),
                "una pista necesita al menos un inicio y un final",
            ));
        }
        if track.repeat == 0 || track.repeat > 30 {
            errs.push(fail(
                at("repeat"),
                "repeat debe estar entre 1 y 30".into(),
                "usa 1 para un movimiento que ocurre una vez",
            ));
        }
        if let Some([px, py]) = track.pivot
            && !((0.0..=1.0).contains(&px) && (0.0..=1.0).contains(&py))
        {
            errs.push(fail(
                at("pivot"),
                "pivot va de 0 a 1 en cada eje".into(),
                "[0.5, 0.5] es el centro; [0, 0] la esquina superior izquierda",
            ));
        }
        let mut last = -1.0_f32;
        for (k, key) in track.keys.iter().enumerate() {
            let kp = format!("/motion/tracks/{i}/keys/{k}");
            let bad = |what: &str, v: f32, range: &str| {
                fail(
                    format!("{kp}/{what}"),
                    format!("{what} = {v} fuera de rango ({range})"),
                    "revisa las unidades: x e y van en unidades del viewBox",
                )
            };
            if !(0.0..=1.0).contains(&key.t) || key.t <= last {
                errs.push(fail(
                    format!("{kp}/t"),
                    "t debe estar entre 0 y 1 y crecer de un fotograma al siguiente".into(),
                    "t es la fracción de la duración de la escena: 0 al empezar, 1 al terminar",
                ));
            }
            last = key.t;
            if key.x.abs() > limit {
                errs.push(bad("x", key.x, "±3 veces el ancho"));
            }
            if key.y.abs() > limit {
                errs.push(bad("y", key.y, "±3 veces el ancho"));
            }
            if key.r.abs() > 3600.0 {
                errs.push(bad("r", key.r, "±3600 grados"));
            }
            if !(0.0..=8.0).contains(&key.s) {
                errs.push(bad("s", key.s, "0 a 8"));
            }
            if !(0.0..=1.0).contains(&key.o) {
                errs.push(bad("o", key.o, "0 a 1"));
            }
            if let Some(d) = key.d
                && !(0.0..=1.0).contains(&d)
            {
                errs.push(bad("d", d, "0 a 1"));
            }
        }
        if errs.len() > 20 {
            break;
        }
    }
    if errs.is_empty() { Ok(()) } else { Err(errs) }
}

fn sanitize(svg: &str, profile: Profile) -> Result<String, Vec<ValidationIssue>> {
    let (max_bytes, max_nodes) = match profile {
        Profile::Fragment => (MAX_BYTES, MAX_NODES),
        Profile::Art => (ART_MAX_BYTES, ART_MAX_NODES),
        Profile::Assets => (ASSETS_MAX_BYTES, ASSETS_MAX_NODES),
        Profile::ArtStored => (EXPANDED_MAX_BYTES, EXPANDED_MAX_NODES),
    };
    let mut errs: Vec<ValidationIssue> = Vec::new();
    if svg.len() > max_bytes {
        errs.push(issue(
            format!("dibujo de {} bytes (> {max_bytes})", svg.len()),
            HINT,
        ));
        return Err(errs);
    }
    let low = svg.to_ascii_lowercase();
    for (needle, why) in [
        ("<script", "<script> no permitido"),
        ("foreignobject", "<foreignObject> no permitido"),
        ("@import", "@import no permitido"),
        ("javascript:", "esquema javascript: no permitido"),
        ("<!", "comentarios, CDATA y DOCTYPE no permitidos"),
        ("<?", "instrucciones de proceso no permitidas"),
    ] {
        if low.contains(needle) {
            errs.push(issue(why, HINT));
        }
    }
    if !errs.is_empty() {
        return Err(errs);
    }
    let trimmed = svg.trim();
    let doc = if trimmed.starts_with("<svg") {
        trimmed.to_string()
    } else {
        format!("<svg>{trimmed}</svg>")
    };
    let mut reader = Reader::from_str(&doc);
    let mut out = String::new();
    let (mut depth, mut nodes) = (0usize, 0usize);
    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                push_start(&e, depth, profile, &mut out, &mut nodes, &mut errs, false);
                depth += 1;
            }
            Ok(Event::Empty(e)) => {
                push_start(&e, depth, profile, &mut out, &mut nodes, &mut errs, true)
            }
            Ok(Event::End(e)) => {
                depth = depth.saturating_sub(1);
                if depth > 0 {
                    out.push_str(&format!("</{}>", e.name().as_ref()));
                }
            }
            Ok(Event::Text(t)) => {
                let raw: &str = t.as_ref();
                if !raw.trim().is_empty() {
                    errs.push(issue(
                        "texto dentro del SVG no permitido (sin <text>)",
                        HINT,
                    ));
                }
            }
            Ok(Event::Eof) => break,
            Ok(_) => errs.push(issue(
                "nodo no permitido (comentario, CDATA, entidad o instruccion)",
                HINT,
            )),
            Err(e) => {
                errs.push(issue(format!("XML mal formado: {e}"), HINT));
                break;
            }
        }
        if errs.len() > 20 {
            break;
        }
    }
    if nodes > max_nodes {
        errs.push(issue(format!("{nodes} nodos (> {max_nodes})"), HINT));
    }
    if errs.is_empty() { Ok(out) } else { Err(errs) }
}

#[cfg(test)]
mod art_tests {
    use super::*;

    const CANVAS: (u32, u32) = (1920, 1080);

    #[test]
    fn a_full_scene_is_sanitized_and_its_top_level_groups_become_actors() {
        let filler = r##"<circle cx="10" cy="10" r="5" fill="#fff"/>"##.repeat(30);
        let svg = format!(
            r##"<svg viewBox="0 0 1600 900"><rect width="1600" height="900" fill="#1e2026"/><g id="sol"><circle cx="800" cy="400" r="200" fill="#ffd23f" clip-path="url(#c)"/>{filler}</g><defs><clipPath id="c"><rect width="10" height="10"/></clipPath></defs></svg>"##
        );
        let clean = sanitize_art(&svg, CANVAS).expect("válida");
        assert_eq!(clean.viewbox, "0 0 1600 900");
        assert!(clean.svg.contains("class=\"k-art\""), "{}", clean.svg);
        assert!(clean.svg.contains("fill=\"#1e2026\""));
        // Volver a sanear lo ya saneado da lo mismo (se hace al guardar la spec).
        let wrapped = format!("<svg viewBox=\"{}\">{}</svg>", clean.viewbox, clean.svg);
        assert_eq!(sanitize_art(&wrapped, CANVAS).unwrap(), clean);
    }

    #[test]
    fn a_full_scene_rejects_scripts_text_styles_external_images_and_the_wrong_ratio() {
        let bad = |body: &str| {
            sanitize_art(
                &format!("<svg viewBox=\"0 0 1600 900\">{body}</svg>"),
                CANVAS,
            )
            .is_err()
        };
        assert!(bad("<script>alert(1)</script>"));
        assert!(bad("<g onclick=\"x()\"/>"));
        assert!(bad("<g style=\"fill:red\"/>"));
        assert!(bad("<image href=\"https://x/y.png\"/>"));
        assert!(bad("<text>hola</text>"));
        assert!(bad(
            "<rect width=\"1\" height=\"1\" fill=\"url(https://x)\"/>"
        ));
        assert!(sanitize_art("<svg viewBox=\"0 0 900 1600\"><g/></svg>", CANVAS).is_err());
        assert!(sanitize_art("<g/>", CANVAS).is_err());
        // Un fragmento pequeño sigue sin admitir hex ni clipPath.
        assert!(sanitize_svg("<rect width=\"1\" height=\"1\" fill=\"#fff\"/>").is_err());
    }

    #[test]
    fn motion_tracks_must_point_at_real_ids_and_sane_numbers() {
        let svg = r##"<g id="diablo"><rect width="10" height="10"/></g>"##;
        let motion = |v: serde_json::Value| -> ferimenty_domain::ArtMotion {
            serde_json::from_value(v).unwrap()
        };
        let ok = motion(
            serde_json::json!({"tracks":[{"target":"diablo","keys":[{"t":0,"x":-600},{"t":0.5}]}]}),
        );
        assert!(check_art_motion(svg, "0 0 1600 900", &ok).is_ok());
        let ghost =
            motion(serde_json::json!({"tracks":[{"target":"fantasma","keys":[{"t":0},{"t":1}]}]}));
        let e = check_art_motion(svg, "0 0 1600 900", &ghost).unwrap_err();
        assert!(e[0].message.contains("fantasma"), "{e:?}");
        let far = motion(
            serde_json::json!({"tracks":[{"target":"diablo","keys":[{"t":0,"x":99999},{"t":1}]}]}),
        );
        assert!(check_art_motion(svg, "0 0 1600 900", &far).is_err());
        let backwards = motion(
            serde_json::json!({"tracks":[{"target":"diablo","keys":[{"t":0.8},{"t":0.2}]}]}),
        );
        assert!(check_art_motion(svg, "0 0 1600 900", &backwards).is_err());
        let one_key = motion(serde_json::json!({"tracks":[{"target":"diablo","keys":[{"t":0}]}]}));
        assert!(check_art_motion(svg, "0 0 1600 900", &one_key).is_err());
    }
}
