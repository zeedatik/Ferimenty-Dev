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

fn check_attr(tag: &str, name: &str, val: &str, depth0: bool) -> Result<(), String> {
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
        "fill" | "stroke" | "stop-color" => r.color.is_match(val),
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
    depth0: bool,
    out: &mut String,
    nodes: &mut usize,
    errs: &mut Vec<ValidationIssue>,
    empty: bool,
) {
    let tag = e.name().as_ref().to_string();
    if !TAGS.contains(&tag.as_str()) {
        errs.push(issue(format!("etiqueta <{tag}> no permitida"), HINT));
        return;
    }
    let mut attrs: Vec<(String, String)> = Vec::new();
    for a in e.attributes() {
        match a {
            Ok(a) => {
                let k = a.key.as_ref().to_string();
                let v = a.value.to_string();
                match check_attr(&tag, &k, &v, depth0) {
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
    let mut errs: Vec<ValidationIssue> = Vec::new();
    if svg.len() > MAX_BYTES {
        errs.push(issue(
            format!("fragmento de {} bytes (> {MAX_BYTES})", svg.len()),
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
                push_start(&e, depth == 0, &mut out, &mut nodes, &mut errs, false);
                depth += 1;
            }
            Ok(Event::Empty(e)) => {
                push_start(&e, depth == 0, &mut out, &mut nodes, &mut errs, true)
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
    if nodes > MAX_NODES {
        errs.push(issue(format!("{nodes} nodos (> {MAX_NODES})"), HINT));
    }
    if errs.is_empty() { Ok(out) } else { Err(errs) }
}
