//! Biblioteca de símbolos (contrato v13, `docs/contratos/CAMBIO-13.md`): iconos SVG de licencia
//! permisiva (Tabler Icons, MIT) con palabras clave en español y un embedding precalculado.
//!
//! Tres piezas, todas deterministas y sin red:
//!
//! 1. **Saneador estricto** (`sanitize_icon`): lista blanca de elementos y atributos, sin script, sin
//!    `href`, sin `style`, sin entidades ni `foreignObject`; lo que sobrevive se vuelve a serializar solo
//!    con valores validados (nunca se copia el texto original). Coherente con `SEGURIDAD-ENTRADAS.md`:
//!    el HTML de la escena ya lleva una CSP cerrada, esto es la segunda barrera.
//! 2. **Adaptador de estilo** (`style_symbol`): convierte el trazo monocromo de 24x24 en un `<symbol>` de
//!    200x200 con el lenguaje del catálogo propio (disco de un token de la paleta, contorno `--ink` y el
//!    glifo con el trazo grueso y redondeado de los props), de modo que combine con cualquier estilo.
//! 3. **Recuperación** (`Library::search`): léxica (palabras clave y alias, sin tildes ni plurales) y, si
//!    el que llama aporta el vector de la consulta, por coseno con los embeddings guardados.

use crate::brief::{stem, words_of};
use crate::{ASSETS, asset_str};
use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};
use serde::Deserialize;
use std::fmt::Write as _;
use std::sync::OnceLock;

pub const MAX_ICON_BYTES: usize = 16 * 1024;
pub const MAX_ICON_NODES: usize = 64;
pub const MAX_PATH_CHARS: usize = 4096;
const SVG_NS: &str = "http://www.w3.org/2000/svg";
/// Tokens de paleta con los que se rellena el disco (todos existen en cualquier estilo).
const DISCS: &[&str] = &["amarillo", "celeste", "rosa", "naranja", "verde", "blanco"];

// ------------------------------------------------------------------ saneador

/// Forma validada: la etiqueta y sus atributos ya comprobados.
#[derive(Clone, Debug, PartialEq)]
pub struct Shape {
    pub tag: &'static str,
    pub attrs: Vec<(&'static str, String)>,
}

const SHAPES: &[&str] = &[
    "path", "circle", "ellipse", "rect", "line", "polyline", "polygon", "g",
];

fn num_ok(v: &str) -> bool {
    v.len() <= 16
        && !v.is_empty()
        && v.parse::<f32>()
            .is_ok_and(|n| n.is_finite() && n.abs() <= 1000.0)
        && v.chars().all(|c| c.is_ascii_digit() || "+-.eE".contains(c))
}

fn data_ok(v: &str, max: usize) -> bool {
    v.len() <= max
        && v.chars()
            .all(|c| c.is_ascii_digit() || "MmLlHhVvCcSsQqTtAaZzeE.,+- \t\n".contains(c))
}

/// ¿El atributo `name` de la etiqueta `tag` admite el valor `v`? Devuelve el nombre canónico.
fn attr_ok(tag: &str, name: &str, v: &str) -> Option<&'static str> {
    let numeric: &[&'static str] = match tag {
        "circle" => &["cx", "cy", "r"],
        "ellipse" => &["cx", "cy", "rx", "ry"],
        "rect" => &["x", "y", "width", "height", "rx", "ry"],
        "line" => &["x1", "y1", "x2", "y2"],
        _ => &[],
    };
    if let Some(n) = numeric.iter().find(|n| **n == name) {
        return num_ok(v).then_some(*n);
    }
    match (name, tag) {
        ("d", "path") => data_ok(v, MAX_PATH_CHARS).then_some("d"),
        ("points", "polyline" | "polygon") => data_ok(v, MAX_PATH_CHARS).then_some("points"),
        ("fill", _) => matches!(v, "none" | "currentColor").then_some("fill"),
        ("stroke", _) => matches!(v, "none" | "currentColor").then_some("stroke"),
        ("stroke-width", _) => num_ok(v).then_some("stroke-width"),
        ("stroke-linecap", _) => {
            matches!(v, "round" | "butt" | "square").then_some("stroke-linecap")
        }
        ("stroke-linejoin", _) => {
            matches!(v, "round" | "miter" | "bevel").then_some("stroke-linejoin")
        }
        ("opacity", _) => (num_ok(v) && v.parse::<f32>().is_ok_and(|n| (0.0..=1.0).contains(&n)))
            .then_some("opacity"),
        _ => None,
    }
}

fn read_attrs(e: &BytesStart<'_>) -> Result<Vec<(String, String)>, String> {
    let mut out = Vec::new();
    for a in e.attributes() {
        let a = a.map_err(|x| format!("atributo mal formado: {x}"))?;
        let name = a.key.as_ref().to_string();
        let raw: &str = &a.value;
        if raw.contains('&') || raw.contains('<') {
            return Err(format!("entidad o marcado en el atributo `{name}`"));
        }
        out.push((name, raw.to_string()));
    }
    Ok(out)
}

/// Saneador estricto de un icono SVG. Devuelve las formas validadas (sin el `<svg>` exterior) o el
/// motivo del rechazo. El `<svg>` raíz debe ser el de Tabler: lienzo 24x24, trazo `currentColor`.
pub fn sanitize_icon(raw: &str) -> Result<Vec<Shape>, String> {
    if raw.len() > MAX_ICON_BYTES {
        return Err(format!("más de {MAX_ICON_BYTES} bytes"));
    }
    if raw.contains('\0') {
        return Err("byte nulo".into());
    }
    let mut reader = Reader::from_str(raw);
    reader.config_mut().check_end_names = true;
    reader.config_mut().expand_empty_elements = true;
    let mut shapes = Vec::new();
    let (mut depth, mut nodes, mut root_seen) = (0usize, 0usize, false);
    loop {
        match reader
            .read_event()
            .map_err(|e| format!("XML inválido: {e}"))?
        {
            Event::Start(e) => {
                let name = e.name().as_ref().to_string();
                nodes += 1;
                if nodes > MAX_ICON_NODES {
                    return Err(format!("más de {MAX_ICON_NODES} nodos"));
                }
                if depth == 0 {
                    if name != "svg" || root_seen {
                        return Err(format!("la raíz debe ser un único <svg>, no <{name}>"));
                    }
                    root_seen = true;
                    check_root(&e)?;
                } else {
                    let Some(&tag) = SHAPES.iter().find(|t| **t == name) else {
                        return Err(format!("etiqueta <{name}> no permitida"));
                    };
                    let mut attrs = Vec::new();
                    for (k, v) in read_attrs(&e)? {
                        let Some(canon) = attr_ok(tag, &k, &v) else {
                            return Err(format!("atributo `{k}` no permitido en <{tag}>"));
                        };
                        attrs.push((canon, v));
                    }
                    if depth > 3 {
                        return Err("anidación excesiva".into());
                    }
                    shapes.push(Shape { tag, attrs });
                }
                depth += 1;
            }
            Event::End(_) => depth = depth.saturating_sub(1),
            Event::Text(t) => {
                if !t.as_ref().chars().all(char::is_whitespace) {
                    return Err("texto dentro del SVG".into());
                }
            }
            Event::Eof => break,
            Event::Decl(_) => {}
            other => return Err(format!("contenido no permitido: {other:?}")),
        }
    }
    if !root_seen || shapes.is_empty() {
        return Err("sin formas".into());
    }
    Ok(shapes)
}

fn check_root(e: &BytesStart<'_>) -> Result<(), String> {
    for (k, v) in read_attrs(e)? {
        let ok = match k.as_str() {
            "xmlns" => v == SVG_NS,
            "width" | "height" => v == "24",
            "viewBox" => v == "0 0 24 24",
            "fill" => v == "none",
            "stroke" => v == "currentColor",
            "stroke-width" => num_ok(&v),
            "stroke-linecap" | "stroke-linejoin" => {
                matches!(v.as_str(), "round" | "butt" | "miter" | "bevel" | "square")
            }
            "class" => {
                v.len() <= 120
                    && v.chars()
                        .all(|c| c.is_ascii_alphanumeric() || " _-".contains(c))
            }
            _ => false,
        };
        if !ok {
            return Err(format!("atributo `{k}` no permitido en <svg>"));
        }
    }
    Ok(())
}

// ------------------------------------------------------------------ adaptador de estilo

fn hash(id: &str) -> usize {
    id.bytes()
        .fold(5381usize, |h, b| h.wrapping_mul(33) ^ usize::from(b))
}

/// `<symbol id="p-ic-ID">` en el lenguaje del catálogo propio: disco de paleta con contorno `--ink` y el
/// glifo con trazo grueso y redondeado. Solo usa valores ya validados por `sanitize_icon`.
pub fn style_symbol(id: &str, shapes: &[Shape]) -> String {
    let mut s = String::new();
    let disc = DISCS[hash(id) % DISCS.len()];
    let _ = write!(
        s,
        "<symbol id=\"p-ic-{id}\" viewBox=\"0 0 200 200\"><circle cx=\"100\" cy=\"100\" r=\"93\" fill=\"var(--tok-{disc})\" stroke=\"var(--ink)\" stroke-width=\"4\"/><ellipse cx=\"72\" cy=\"58\" rx=\"22\" ry=\"11\" transform=\"rotate(-28 72 58)\" fill=\"var(--tok-blanco)\" opacity=\".45\"/><g transform=\"translate(36 36) scale(5.5)\" fill=\"none\" stroke=\"var(--ink)\" stroke-width=\"2.1\" stroke-linecap=\"round\" stroke-linejoin=\"round\">"
    );
    write_shapes(&mut s, shapes, None, false);
    s.push_str("</g></symbol>");
    s
}

/// Arte para objetos dentro de una escena, con color sobre la silueta.
fn scene_symbol(id: &str, shapes: &[Shape]) -> String {
    let mut s = String::new();
    let color = DISCS[hash(id) % DISCS.len()];
    let _ = write!(
        s,
        "<symbol id=\"p-scene-ic-{id}\" viewBox=\"0 0 24 24\"><g fill=\"none\" stroke=\"var(--ink)\" stroke-width=\"2.8\" stroke-linecap=\"round\" stroke-linejoin=\"round\">"
    );
    write_shapes(&mut s, shapes, None, false);
    let _ = write!(
        s,
        "</g><g fill=\"none\" stroke=\"var(--prop-fill,var(--tok-{color}))\" stroke-width=\"1.45\" stroke-linecap=\"round\" stroke-linejoin=\"round\">"
    );
    write_shapes(&mut s, shapes, Some(color), shapes.iter().any(fillable));
    s.push_str("</g></symbol>");
    s
}

fn path_tokens(path: &str) -> impl Iterator<Item = &str> {
    static TOKENS: OnceLock<regex::Regex> = OnceLock::new();
    let parser = TOKENS.get_or_init(|| {
        regex::Regex::new(r"[MmLlHhVvCcSsQqTtAaZz]|[+-]?(?:\d+(?:\.\d*)?|\.\d+)(?:[eE][+-]?\d+)?")
            .expect("SVG path tokens")
    });
    parser.find_iter(path).map(|m| m.as_str())
}

/// Tabler a menudo vuelve al punto inicial sin escribir el comando Z.
fn closed_path(path: &str) -> bool {
    let mut tokens = path_tokens(path);
    let mut command = match tokens.next() {
        Some("M") => "L",
        Some("m") => "l",
        _ => return false,
    };
    let number = |token: Option<&str>| token.and_then(|value| value.parse::<f64>().ok());
    let (Some(x), Some(y)) = (number(tokens.next()), number(tokens.next())) else {
        return false;
    };
    let start = (x, y);
    let mut point = start;
    while let Some(token) = tokens.next() {
        let first = if token.as_bytes()[0].is_ascii_alphabetic() {
            command = token;
            if matches!(command, "Z" | "z") {
                return tokens.next().is_none();
            }
            tokens.next()
        } else {
            Some(token)
        };
        let count = match command {
            "H" | "h" | "V" | "v" => 1,
            "L" | "l" | "T" | "t" => 2,
            "Q" | "q" | "S" | "s" => 4,
            "C" | "c" => 6,
            "A" | "a" => 7,
            _ => return false,
        };
        let mut args = [0.0; 7];
        let mut numbers = std::iter::once(first).chain(tokens.by_ref().map(Some));
        for arg in &mut args[..count] {
            let Some(value) = number(numbers.next().flatten()) else {
                return false;
            };
            *arg = value;
        }
        let offset = if command.as_bytes()[0].is_ascii_lowercase() {
            point
        } else {
            (0.0, 0.0)
        };
        match command {
            "H" | "h" => point.0 = offset.0 + args[0],
            "V" | "v" => point.1 = offset.1 + args[0],
            _ => point = (offset.0 + args[count - 2], offset.1 + args[count - 1]),
        }
    }
    (point.0 - start.0).abs() < 0.001 && (point.1 - start.1).abs() < 0.001
}

/// Extremos de los segmentos visibles. Excluir los puntos de control da una cota inferior.
fn path_y_endpoints(path: &str) -> Option<Vec<f32>> {
    let mut tokens = path_tokens(path).peekable();
    let mut point = [0.0f32; 2];
    let mut start = point;
    let mut endpoints = Vec::new();
    let mut command = "";
    while let Some(token) = tokens.peek().copied() {
        if token.as_bytes()[0].is_ascii_alphabetic() {
            command = tokens.next()?;
        }
        let count = match command.to_ascii_lowercase().as_str() {
            "m" | "l" | "t" => 2,
            "h" | "v" => 1,
            "q" | "s" => 4,
            "c" => 6,
            "a" => 7,
            "z" => {
                point = start;
                command = "";
                continue;
            }
            _ => return None,
        };
        let mut args = [0.0f32; 7];
        for arg in &mut args[..count] {
            *arg = tokens.next()?.parse().ok()?;
        }
        let relative = command.as_bytes()[0].is_ascii_lowercase();
        let origin = if relative { point } else { [0.0, 0.0] };
        let target = match command {
            "H" | "h" => [origin[0] + args[0], point[1]],
            "V" | "v" => [point[0], origin[1] + args[0]],
            _ => [origin[0] + args[count - 2], origin[1] + args[count - 1]],
        };
        if matches!(command, "M" | "m") {
            start = target;
            command = if relative { "l" } else { "L" };
        } else {
            endpoints.extend([point[1], target[1]]);
        }
        point = target;
    }
    Some(endpoints)
}

fn visible_height(shapes: &[Shape]) -> f32 {
    let y_extents = shapes
        .iter()
        .filter_map(|shape| {
            let attr = |key| {
                shape
                    .attrs
                    .iter()
                    .find(|(k, _)| *k == key)
                    .map(|(_, v)| v.as_str())
            };
            let number = |key| attr(key)?.parse::<f32>().ok();
            if attr("opacity") == Some("0")
                || (attr("stroke") == Some("none") && attr("fill") == Some("none"))
            {
                return None;
            }
            let extents = match shape.tag {
                "path" => path_y_endpoints(attr("d")?)?,
                "rect" => {
                    let y = number("y").unwrap_or(0.0);
                    vec![y, y + number("height")?]
                }
                "line" => vec![number("y1")?, number("y2")?],
                "circle" | "ellipse" => {
                    let y = number("cy").unwrap_or(0.0);
                    let radius = number(if shape.tag == "circle" { "r" } else { "ry" })?;
                    vec![y - radius, y + radius]
                }
                "polygon" | "polyline" => attr("points")?
                    .split(|c: char| c.is_ascii_whitespace() || c == ',')
                    .filter(|part| !part.is_empty())
                    .skip(1)
                    .step_by(2)
                    .map(str::parse::<f32>)
                    .collect::<Result<Vec<_>, _>>()
                    .ok()?,
                _ => return None,
            };
            Some(extents)
        })
        .flatten()
        .map(|y| y.clamp(0.0, 24.0));
    let (top, bottom) = y_extents.fold((24.0f32, 0.0f32), |(top, bottom), y| {
        (top.min(y), bottom.max(y))
    });
    (bottom - top).max(0.0) / 24.0
}

fn fillable(shape: &Shape) -> bool {
    !shape.attrs.iter().any(|(key, _)| *key == "fill")
        && (matches!(shape.tag, "circle" | "ellipse" | "rect" | "polygon")
            || (shape.tag == "path"
                && shape.attrs.iter().any(|(k, v)| *k == "d" && closed_path(v))))
}

fn write_shapes(s: &mut String, shapes: &[Shape], color: Option<&str>, ink_details: bool) {
    for sh in shapes {
        // el recuadro de Tabler (`M0 0h24v24H0z` sin trazo) no se dibuja
        if sh
            .attrs
            .iter()
            .any(|(k, v)| *k == "stroke" && v.as_str() == "none")
            && sh
                .attrs
                .iter()
                .any(|(k, v)| *k == "fill" && v.as_str() == "none")
        {
            continue;
        }
        if sh.tag == "g" {
            continue;
        }
        let _ = write!(s, "<{}", sh.tag);
        // Rellena formas cerradas completas. Un path compuesto puede contener trazos abiertos.
        if let Some(color) = color {
            let fill = fillable(sh);
            if fill {
                let _ = write!(s, " fill=\"var(--prop-fill,var(--tok-{color}))\"");
            }
            if (fill || ink_details) && !sh.attrs.iter().any(|(key, _)| *key == "stroke") {
                let _ = write!(s, " stroke=\"var(--ink)\"");
            }
        }
        for (k, v) in &sh.attrs {
            let v = match (*k, v.as_str()) {
                ("fill", "currentColor") => "var(--ink)",
                ("stroke", "currentColor") => "var(--ink)",
                _ => v.as_str(),
            };
            let _ = write!(s, " {k}=\"{v}\"");
        }
        s.push_str("/>");
    }
}

/// Colores por omisión con los que se previsualiza un símbolo fuera de una escena (`<img>` del editor).
const PREVIEW_COLORS: &[(&str, &str)] = &[
    ("var(--ink)", "#231f2b"),
    ("var(--tok-blanco)", "#ffffff"),
    ("var(--tok-amarillo)", "#f5c84c"),
    ("var(--tok-celeste)", "#7cc9ea"),
    ("var(--tok-rosa)", "#f3a3ba"),
    ("var(--tok-naranja)", "#f28c3d"),
    ("var(--tok-verde)", "#72c277"),
];

/// SVG autónomo del símbolo ya estilizado, con colores fijos (sin variables CSS), para la vista previa.
pub fn preview_svg(symbol: &str) -> String {
    let inner = symbol
        .split_once('>')
        .map(|(_, rest)| rest.trim_end_matches("</symbol>"))
        .unwrap_or_default();
    let mut body = inner.to_string();
    for (var, hex) in PREVIEW_COLORS {
        body = body.replace(var, hex);
    }
    let viewbox = symbol
        .split("viewBox=\"")
        .nth(1)
        .and_then(|s| s.split('"').next())
        .unwrap_or("0 0 200 200");
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"{viewbox}\" width=\"96\" height=\"96\">{body}</svg>"
    )
}

// ------------------------------------------------------------------ biblioteca

#[derive(Deserialize)]
struct RawIcon {
    id: String,
    es: Vec<String>,
    #[serde(default)]
    alias: Vec<String>,
    svg: String,
}

#[derive(Deserialize)]
struct RawEmbedding {
    dim: usize,
    n: usize,
    modelo: String,
    #[serde(default)]
    prefijo_consulta: String,
}

#[derive(Deserialize)]
struct RawLibrary {
    fuente: String,
    version: String,
    licencia: String,
    icons: Vec<RawIcon>,
    #[serde(default)]
    embedding: Option<RawEmbedding>,
}

/// Un símbolo de la biblioteca ya saneado y estilizado.
#[derive(Debug)]
pub struct LibIcon {
    pub id: String,
    pub es: Vec<String>,
    pub alias: Vec<String>,
    /// `<symbol id="p-ic-ID">` listo para el HTML de la escena.
    pub symbol: String,
    /// Variante sin contenedor para planos narrativos.
    pub scene_symbol: String,
    /// Cota inferior de la altura visible del trazo dentro del viewBox narrativo.
    pub scene_height_ratio: f32,
    /// Términos normalizados: (fichas sin tilde ni plural, peso, texto original).
    terms: Vec<(Vec<String>, f32, String)>,
    /// Emblemas y rótulos solo responden a su nombre exacto.
    exact_only: bool,
    /// Índice de su fila en `embeddings.bin` (el orden de `iconos.json`).
    row: usize,
}

impl LibIcon {
    /// Id con el que se usa como prop: `ic-…` (trazo) o `fe-…` (ilustrado).
    pub fn prop_id(&self) -> String {
        if crate::objects::is_drawn(&self.id) {
            self.id.clone()
        } else {
            format!("ic-{}", self.id)
        }
    }
}

/// ¿El id de prop pertenece a la biblioteca (trazo o ilustrado)?
pub fn is_library_id(id: &str) -> bool {
    id.starts_with("ic-") || crate::objects::is_drawn(id)
}

#[derive(Debug)]
pub struct Library {
    pub source: String,
    pub version: String,
    pub license: String,
    pub icons: Vec<LibIcon>,
    pub rejected: Vec<(String, String)>,
    embedding: Option<(usize, String, String, Vec<i8>)>,
}

/// Resultado de buscar: el id completo (`ic-...`), la puntuación y cómo se halló.
#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    pub id: String,
    pub score: f32,
    pub via: &'static str,
    pub matched: String,
}

/// Umbral de la recuperación léxica (frase exacta o contenida) y del coseno.
pub const LEXICAL_MIN: f32 = 0.70;
/// Medido con `tools/biblioteca/calibrar.py` (96 consultas de ajuste): con nomic-embed-text el embedding
/// no acertó ninguna consulta que el léxico no resolviera y falló en 3 a 7; solo se acepta con un coseno
/// muy alto. Por eso el uso en ejecución está apagado salvo `FERIMENTY_SYMBOL_EMBEDDINGS=1`.
pub const EMBEDDING_MIN: f32 = 0.80;
/// Con embedding, el mejor debe superar al segundo por este margen o no se acepta (evita falsos amigos).
pub const EMBEDDING_MARGIN: f32 = 0.03;

const FILLER: &[&str] = &[
    "de", "del", "la", "el", "los", "las", "un", "una", "unos", "unas", "al", "en", "con", "y",
    "o", "a", "por", "para", "que", "se", "su", "sus", "mi", "tu",
];

fn norm_tokens(text: &str) -> Vec<String> {
    words_of(&text.to_lowercase().replace("wi-fi", "wifi"))
        .iter()
        .map(|w| crate::objects::plain_word(w))
        .filter(|w| !FILLER.contains(&w.as_str()))
        .map(|w| stem(&w))
        .collect()
}

/// Busca una frase completa, sin tildes ni flexiones simples, en la evidencia del plano.
pub fn mentions_term(term: &str, evidence: &str) -> bool {
    let term = norm_tokens(term);
    !term.is_empty()
        && norm_tokens(evidence)
            .windows(term.len())
            .any(|tokens| tokens == term)
}

impl Library {
    /// Primer símbolo con una glosa principal exactamente igual al sujeto normalizado.
    pub fn literal_id(&self, query: &str) -> Option<String> {
        let tokens = norm_tokens(query);
        self.icons
            .iter()
            .find(|icon| {
                icon.terms
                    .iter()
                    .any(|(term, weight, _)| *weight == 1.0 && *term == tokens)
            })
            .map(LibIcon::prop_id)
    }

    pub fn embedded() -> &'static Library {
        static LIB: OnceLock<Library> = OnceLock::new();
        LIB.get_or_init(|| {
            let mut library = Self::load(
                asset_str("library/iconos.json")
                    .unwrap_or("{\"fuente\":\"\",\"version\":\"\",\"licencia\":\"\",\"icons\":[]}"),
                ASSETS
                    .get_file("library/embeddings.bin")
                    .map(|f| f.contents()),
            )
            .expect("biblioteca de símbolos inválida");
            library.add_objects();
            library
        })
    }

    pub fn load(json: &str, embeddings: Option<&[u8]>) -> Result<Library, String> {
        let raw: RawLibrary =
            serde_json::from_str(json).map_err(|e| format!("iconos.json: {e}"))?;
        let mut icons = Vec::new();
        let mut rejected = Vec::new();
        let mut rows = Vec::new();
        for (row, r) in raw.icons.into_iter().enumerate() {
            rows.push(r.id.clone());
            let id_ok = !r.id.is_empty()
                && r.id.len() <= 48
                && r.id
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
            if !id_ok {
                rejected.push((r.id, "id inválido".into()));
                continue;
            }
            match sanitize_icon(&r.svg) {
                Ok(shapes) => {
                    let mut terms = Vec::new();
                    for (list, w) in [(&r.es, 1.0f32), (&r.alias, 0.7)] {
                        for t in list {
                            let toks = norm_tokens(t);
                            if !toks.is_empty() {
                                terms.push((toks, w, t.clone()));
                            }
                        }
                    }
                    icons.push(LibIcon {
                        symbol: style_symbol(&r.id, &shapes),
                        scene_symbol: scene_symbol(&r.id, &shapes),
                        scene_height_ratio: visible_height(&shapes),
                        id: r.id,
                        es: r.es,
                        alias: r.alias,
                        terms,
                        exact_only: false,
                        row,
                    });
                }
                Err(why) => rejected.push((r.id, why)),
            }
        }
        let embedding = match (raw.embedding, embeddings) {
            (Some(e), Some(bytes)) if bytes.len() == e.dim * e.n && e.n == rows.len() => Some((
                e.dim,
                e.modelo,
                e.prefijo_consulta,
                bytes.iter().map(|b| *b as i8).collect(),
            )),
            _ => None,
        };
        Ok(Library {
            source: raw.fuente,
            version: raw.version,
            license: raw.licencia,
            icons,
            rejected,
            embedding,
        })
    }

    /// Los objetos ilustrados van delante: con la misma glosa ganan al icono de línea.
    fn add_objects(&mut self) {
        let symbols = crate::objects::symbols();
        let objects = crate::objects::sheets().values().filter_map(|sheet| {
            let symbol = symbols.get(&sheet.id)?.clone();
            let terms = sheet
                .es
                .iter()
                // Las piezas sueltas se piden por id: ninguna palabra las busca.
                .filter(|_| !sheet.pieza)
                .filter_map(|gloss| {
                    // Una palabra ambigua se sugiere, pero no resuelve sola.
                    let weight =
                        if sheet.es_ambiguas.contains(gloss) && !sheet.es_defecto.contains(gloss) {
                            0.5
                        } else if sheet.solo_cabeza {
                            0.9
                        } else {
                            1.0
                        };
                    let tokens = norm_tokens(gloss);
                    (!tokens.is_empty()).then(|| (tokens, weight, gloss.clone()))
                })
                .collect();
            Some(LibIcon {
                id: sheet.id.clone(),
                es: sheet.es.clone(),
                alias: sheet.en.clone(),
                scene_symbol: symbol.clone(),
                symbol,
                scene_height_ratio: 1.0 / sheet.ancho_sobre_alto.max(1.0),
                terms,
                exact_only: sheet.texto_o_emblema,
                row: usize::MAX,
            })
        });
        let mut all: Vec<_> = objects.collect();
        all.append(&mut self.icons);
        self.icons = all;
    }

    pub fn get(&self, id: &str) -> Option<&LibIcon> {
        let id = id.strip_prefix("ic-").unwrap_or(id);
        self.icons.iter().find(|i| i.id == id)
    }

    /// Etiqueta legible de un símbolo (su primer término en español).
    pub fn label(&self, id: &str) -> Option<&str> {
        self.get(id).and_then(|i| i.es.first()).map(String::as_str)
    }

    /// La recuperación por alias es una sugerencia. La aceptación exige una glosa principal.
    pub fn has_primary_term(&self, id: &str, evidence: &str) -> bool {
        self.get(id)
            .is_some_and(|icon| icon.es.iter().any(|term| mentions_term(term, evidence)))
    }

    /// Comprueba la identidad del sujeto, sin aceptar una glosa incluida en otra más específica.
    pub fn matches_primary_term(&self, id: &str, evidence: &str) -> bool {
        let evidence = norm_tokens(evidence);
        !evidence.is_empty()
            && self
                .get(id)
                .is_some_and(|icon| icon.es.iter().any(|term| norm_tokens(term) == evidence))
    }

    pub fn contains(&self, prop_id: &str) -> bool {
        is_library_id(prop_id) && self.get(prop_id).is_some()
    }

    /// Modelo y prefijo de consulta de los embeddings guardados, si los hay.
    pub fn embedding_info(&self) -> Option<(&str, &str, usize)> {
        self.embedding
            .as_ref()
            .map(|(d, m, p, _)| (m.as_str(), p.as_str(), *d))
    }

    /// Puntuación léxica de una consulta contra un icono: 1,0 coincidencia exacta con un término
    /// principal; 0,85 el término está contenido en la consulta; 0,75 la consulta es el núcleo de un
    /// término más largo; 0,4 coincidencia parcial. Los alias pesan 0,7.
    fn lexical(&self, icon: &LibIcon, q: &[String]) -> (f32, String) {
        let mut best = (0.0f32, String::new());
        for (toks, w, text) in &icon.terms {
            if icon.exact_only && toks != q {
                continue;
            }
            if icon.row == usize::MAX && toks != q && !q.windows(toks.len()).any(|w| w == toks) {
                continue;
            }
            let s = if toks == q {
                1.0
            } else if q.windows(toks.len()).any(|win| win == toks.as_slice()) {
                0.85
            } else if toks.windows(q.len()).any(|win| win == q) {
                0.75
            } else {
                let common = q.iter().filter(|t| toks.contains(t)).count();
                if common == 0 {
                    0.0
                } else {
                    0.4 * common as f32 / q.len().max(toks.len()) as f32 * 2.0
                }
            };
            let s = s * w;
            if s > best.0 {
                best = (s, text.clone());
            }
        }
        best
    }

    /// Candidatos ordenados (mayor puntuación primero; empate por id). `qvec` es el vector de la
    /// consulta (ya con el prefijo del modelo) si el que llama pudo calcularlo; sin él la búsqueda es
    /// solo léxica. Los candidatos léxicos por debajo de `LEXICAL_MIN` y los de embedding por debajo de
    /// `EMBEDDING_MIN` se devuelven igualmente (para mostrar alternativas); quien resuelve aplica el umbral.
    pub fn search(&self, query: &str, limit: usize, qvec: Option<&[f32]>) -> Vec<Hit> {
        let q = norm_tokens(query);
        if q.is_empty() {
            return Vec::new();
        }
        let mut hits: Vec<Hit> = Vec::new();
        for icon in &self.icons {
            let (s, matched) = self.lexical(icon, &q);
            let mut via = "lexico";
            let mut score = s;
            let mut matched = matched;
            if let (Some(v), Some((dim, _, _, data))) = (qvec, &self.embedding)
                && v.len() == *dim
                && icon.row != usize::MAX
            {
                let row = &data[icon.row * dim..(icon.row + 1) * dim];
                let dot: f32 = row
                    .iter()
                    .zip(v)
                    .map(|(a, b)| f32::from(*a) / 127.0 * b)
                    .sum();
                let norm = v.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-6);
                let cos = dot / norm;
                if s < LEXICAL_MIN && cos > score {
                    score = cos;
                    via = "embedding";
                    matched = icon.es.first().cloned().unwrap_or_default();
                }
            }
            if score > 0.0 {
                hits.push(Hit {
                    id: icon.prop_id(),
                    score,
                    via,
                    matched,
                });
            }
        }
        hits.sort_by(|a, b| {
            b.score
                .partial_cmp(&a.score)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a.id.cmp(&b.id))
        });
        hits.truncate(limit);
        hits
    }

    /// Resuelve con umbral: el mejor candidato léxico si llega a `LEXICAL_MIN`; si no, el mejor por
    /// embedding si llega a `EMBEDDING_MIN` y supera al segundo por `EMBEDDING_MARGIN`.
    pub fn resolve(&self, query: &str, qvec: Option<&[f32]>) -> Option<Hit> {
        let hits = self.search(query, 3, qvec);
        let best = hits.first()?;
        match best.via {
            "lexico" if best.score >= LEXICAL_MIN => Some(best.clone()),
            "embedding" if best.score >= EMBEDDING_MIN => {
                let second = hits.get(1).map_or(0.0, |h| h.score);
                (best.score - second >= EMBEDDING_MARGIN).then(|| best.clone())
            }
            _ => None,
        }
    }
}
