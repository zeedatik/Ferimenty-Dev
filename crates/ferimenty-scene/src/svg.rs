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

/// Nivel cinematográfico (opcional por proyecto): más espacio, filtros acotados, patrones y mezcla de capas.
pub const CINE_ART_MAX_BYTES: usize = 400 * 1024;
pub const CINE_ART_MAX_NODES: usize = 3000;
pub const CINE_ASSETS_MAX_BYTES: usize = 640 * 1024;
pub const CINE_ASSETS_MAX_NODES: usize = 5000;
pub const CINE_EXPANDED_MAX_BYTES: usize = 1536 * 1024;
pub const CINE_EXPANDED_MAX_NODES: usize = 12000;
/// Filtros definidos y usos de `filter=` por escena: un filtro grande sobre un lienzo de cine es lo que más cuesta.
pub const CINE_MAX_FILTERS: usize = 24;
pub const CINE_MAX_FILTER_USES: usize = 80;
pub const CINE_MOTION_MAX_TRACKS: usize = 120;
pub const CINE_MOTION_MAX_KEYS: usize = 32;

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
/// Elementos del nivel cinematográfico: filtros (desenfoque, ruido, luz, desplazamiento, color) y patrones.
/// Sin `feImage` (referencia externa), sin `<style>`, sin `<text>` ni scripts.
const CINE_TAGS: &[&str] = &[
    "image",
    "filter",
    "pattern",
    "feGaussianBlur",
    "feTurbulence",
    "feDisplacementMap",
    "feColorMatrix",
    "feBlend",
    "feComposite",
    "feMerge",
    "feMergeNode",
    "feOffset",
    "feFlood",
    "feMorphology",
    "feComponentTransfer",
    "feFuncR",
    "feFuncG",
    "feFuncB",
    "feFuncA",
    "feDiffuseLighting",
    "feSpecularLighting",
    "feDistantLight",
    "fePointLight",
];

fn one_of(val: &str, options: &[&str]) -> bool {
    options.contains(&val)
}

/// Lista de números cuyo valor absoluto no pasa de `max`.
fn numbers_up_to(val: &str, max: f64) -> bool {
    res().list.is_match(val)
        && val.split([' ', ',']).filter(|t| !t.is_empty()).all(|t| {
            t.parse::<f64>()
                .is_ok_and(|n| n.is_finite() && n.abs() <= max)
        })
        && val.split([' ', ',']).filter(|t| !t.is_empty()).count() <= 24
}

/// Atributos del nivel cinematográfico. `None` si el atributo no es de este nivel.
fn check_cine_attr(name: &str, val: &str) -> Option<bool> {
    let r = res();
    Some(match name {
        "filter" => r.url.is_match(val),
        "style" => Regex::new(r"^mix-blend-mode:\s*(normal|multiply|screen|overlay|darken|lighten|color-dodge|color-burn|hard-light|soft-light|difference|exclusion);?$")
            .is_ok_and(|re| re.is_match(val)),
        "in" | "in2" | "result" => r.id.is_match(val),
        "stdDeviation" => numbers_up_to(val, 120.0),
        "baseFrequency" => numbers_up_to(val, 3.0),
        "numOctaves" => val.parse::<u32>().is_ok_and(|n| (1..=6).contains(&n)),
        "seed" | "k1" | "k2" | "k3" | "k4" | "z" | "pointsAtX" | "pointsAtY" | "pointsAtZ" => {
            numbers_up_to(val, 100000.0)
        }
        "scale" => numbers_up_to(val, 300.0),
        "dx" | "dy" => numbers_up_to(val, 2000.0),
        "radius" => numbers_up_to(val, 24.0),
        "surfaceScale" | "diffuseConstant" | "specularConstant" | "specularExponent" | "azimuth"
        | "elevation" | "slope" | "intercept" | "amplitude" | "exponent" | "flood-opacity" => {
            numbers_up_to(val, 1000.0)
        }
        "values" | "tableValues" => numbers_up_to(val, 1000.0),
        "type" => one_of(
            val,
            &[
                "matrix", "saturate", "hueRotate", "luminanceToAlpha", "fractalNoise", "turbulence",
                "identity", "table", "discrete", "linear", "gamma",
            ],
        ),
        "mode" => one_of(val, &["normal", "multiply", "screen", "darken", "lighten"]),
        "operator" => one_of(
            val,
            &["over", "in", "out", "atop", "xor", "arithmetic", "erode", "dilate"],
        ),
        "xChannelSelector" | "yChannelSelector" => one_of(val, &["R", "G", "B", "A"]),
        "filterUnits" | "primitiveUnits" | "patternUnits" | "patternContentUnits" => {
            one_of(val, &["userSpaceOnUse", "objectBoundingBox"])
        }
        "stitchTiles" => one_of(val, &["stitch", "noStitch"]),
        "color-interpolation-filters" => one_of(val, &["sRGB", "linearRGB", "auto"]),
        "flood-color" | "lighting-color" => r.color.is_match(val) || r.hex.is_match(val),
        _ => return None,
    })
}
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
    cine: bool,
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
        "gradientTransform" | "patternTransform" if profile.rich() => {
            check_attr(tag, "transform", val, depth0, profile, cine)?;
            true
        }
        n if cine && profile.rich() && check_cine_attr(n, val).is_some() => {
            check_cine_attr(n, val) == Some(true)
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

const PNG_PREFIX: &str = "data:image/png;base64,";
pub const MAX_PNG_LAYERS: usize = 4;
pub const MAX_PNG_EDGE: u32 = 2048;

/// El navegador solo recibe píxeles recodificados. Descarta metadatos, animación y datos anexos.
pub(crate) fn normalize_png(uri: &str) -> Result<String, String> {
    normalize_layer(uri).map(|(uri, _)| uri)
}

pub(crate) fn normalize_layer(uri: &str) -> Result<(String, crate::lighting::Environment), String> {
    use base64::{Engine, engine::general_purpose::STANDARD};
    use image::{ImageDecoder, codecs::png::PngDecoder};
    use std::io::Cursor;
    let invalid = || {
        "se requiere un PNG estático válido de hasta 2048 × 2048 en data:image/png;base64,"
            .to_string()
    };
    let bytes = STANDARD
        .decode(uri.strip_prefix(PNG_PREFIX).ok_or_else(invalid)?)
        .map_err(|_| invalid())?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(MAX_PNG_EDGE);
    limits.max_image_height = Some(MAX_PNG_EDGE);
    limits.max_alloc = Some(32 * 1024 * 1024);
    let decoder = PngDecoder::with_limits(Cursor::new(bytes), limits).map_err(|_| invalid())?;
    if decoder.is_apng().map_err(|_| invalid())? || decoder.total_bytes() > 16 * 1024 * 1024 {
        return Err(invalid());
    }
    let pixels = image::DynamicImage::from_decoder(decoder)
        .map_err(|_| invalid())?
        .into_rgba8();
    let mut out = Cursor::new(Vec::new());
    pixels
        .write_to(&mut out, image::ImageFormat::Png)
        .map_err(|_| invalid())?;
    if out.get_ref().len() > CINE_EXPANDED_MAX_BYTES * 3 / 4 {
        return Err("PNG normalizado demasiado grande".into());
    }
    Ok((
        format!("{PNG_PREFIX}{}", STANDARD.encode(out.into_inner())),
        crate::lighting::Environment::sample(&pixels),
    ))
}

fn push_start(
    e: &BytesStart<'_>,
    depth: usize,
    profile: Profile,
    cine: bool,
    out: &mut String,
    nodes: &mut usize,
    errs: &mut Vec<ValidationIssue>,
    empty: bool,
) {
    let depth0 = depth == 0;
    let tag = e.name().as_ref().to_string();
    let cine_tag = cine && profile.rich() && CINE_TAGS.contains(&tag.as_str());
    if !TAGS.contains(&tag.as_str())
        && !(profile.rich() && ART_TAGS.contains(&tag.as_str()))
        && !cine_tag
    {
        errs.push(issue(format!("etiqueta <{tag}> no permitida"), HINT));
        return;
    }
    let mut attrs: Vec<(String, String)> = Vec::new();
    for a in e.attributes() {
        match a {
            Ok(a) => {
                let k = a.key.as_ref().to_string();
                let v = a.value.to_string();
                if tag == "image" && k == "href" {
                    match normalize_png(&v) {
                        Ok(uri) => attrs.push((k, uri)),
                        Err(msg) => {
                            errs.push(issue(msg, "usa una capa PNG local, sin URL externa"))
                        }
                    }
                    continue;
                }
                match check_attr(&tag, &k, &v, depth0, profile, cine) {
                    Ok(()) => attrs.push((k.replace("xlink:", ""), v)),
                    Err(m) => errs.push(issue(m, HINT)),
                }
            }
            Err(e) => errs.push(issue(format!("atributo mal formado: {e}"), HINT)),
        }
    }
    if tag == "image"
        && (!empty
            || depth0
            || !["href", "width", "height"]
                .iter()
                .all(|key| attrs.iter().any(|(k, _)| k == key)))
    {
        errs.push(issue(
            "capa PNG incompleta",
            "usa <image width=… height=… href=…/>",
        ));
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
    sanitize(svg, Profile::Fragment, false)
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
    sanitize_art_in(svg, canvas, Profile::Art, false)
}

/// Lo mismo con el nivel cinematográfico del proyecto (`cine`): filtros acotados, patrones y límites mayores.
pub fn sanitize_art_for(
    svg: &str,
    canvas: (u32, u32),
    cine: bool,
) -> Result<CleanArt, Vec<ValidationIssue>> {
    sanitize_art_in(svg, canvas, Profile::Art, cine)
}

/// Lo mismo para una escena ya guardada, con sus piezas expandidas (límites mayores).
pub fn sanitize_art_stored(
    svg: &str,
    canvas: (u32, u32),
) -> Result<CleanArt, Vec<ValidationIssue>> {
    sanitize_art_in(svg, canvas, Profile::ArtStored, false)
}

/// Escena guardada de un proyecto con nivel cinematográfico.
pub fn sanitize_art_stored_for(
    svg: &str,
    canvas: (u32, u32),
    cine: bool,
) -> Result<CleanArt, Vec<ValidationIssue>> {
    sanitize_art_in(svg, canvas, Profile::ArtStored, cine)
}

/// Biblioteca de piezas reutilizables: SVG con `<defs>` (o grupos sueltos) cuyos elementos llevan `id`.
pub fn sanitize_assets(svg: &str) -> Result<String, Vec<ValidationIssue>> {
    sanitize(svg, Profile::Assets, false)
}

/// Biblioteca de piezas con el nivel cinematográfico del proyecto.
pub fn sanitize_assets_for(svg: &str, cine: bool) -> Result<String, Vec<ValidationIssue>> {
    sanitize(svg, Profile::Assets, cine)
}

/// Cantidad de elementos de un SVG ya saneado.
pub fn count_nodes(clean: &str) -> usize {
    clean.matches('<').count() - clean.matches("</").count()
}

/// Un retrato y un fondo rasterizados no precisan decenas de adornos vectoriales.
/// Trabaja solo sobre imágenes normalizadas por el saneador. Lee la cabecera IHDR.
pub fn art_minimum(clean: &str, cine: bool) -> usize {
    use base64::{Engine, engine::general_purpose::STANDARD};
    if !cine {
        return ART_MIN_NODES;
    }
    let substantial = clean
        .split(PNG_PREFIX)
        .skip(1)
        .filter(|tail| {
            let Some(header) = tail.get(..32).and_then(|s| STANDARD.decode(s).ok()) else {
                return false;
            };
            header.len() == 24
                && header[16..24]
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .all(|&n| u32::from_be_bytes(n) >= 256)
        })
        .count();
    if substantial >= 2 { 6 } else { ART_MIN_NODES }
}

fn sanitize_art_in(
    svg: &str,
    canvas: (u32, u32),
    profile: Profile,
    cine: bool,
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
    let clean = sanitize(svg, profile, cine)?;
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
    check_art_motion_for(art_svg, viewbox, motion, false)
}

/// Como `check_art_motion`, con los límites del nivel cinematográfico si el proyecto lo tiene.
pub fn check_art_motion_for(
    art_svg: &str,
    viewbox: &str,
    motion: &ferimenty_domain::ArtMotion,
    cine: bool,
) -> Result<(), Vec<ValidationIssue>> {
    let (max_tracks, max_keys) = if cine {
        (CINE_MOTION_MAX_TRACKS, CINE_MOTION_MAX_KEYS)
    } else {
        (MOTION_MAX_TRACKS, MOTION_MAX_KEYS)
    };
    let fail = |path: String, m: String, hint: &str| ValidationIssue {
        code: "motion_rejected".into(),
        path,
        message: m,
        hint: Some(hint.into()),
        fix: None,
    };
    let mut errs = Vec::new();
    if let Some(rig) = &motion.rig {
        errs.extend(crate::rig::check(art_svg, rig, cine));
        for arm in rig["arms"].as_array().into_iter().flatten() {
            if motion.tracks.iter().any(|track| {
                ["upper", "lower", "hand"]
                    .iter()
                    .any(|f| arm[*f] == track.target)
            }) {
                errs.push(fail(
                    "/motion/rig/arms".into(),
                    "una pista desplaza un segmento controlado por la articulación".into(),
                    "anima el objetivo o el cuerpo, no los segmentos resueltos",
                ));
            }
        }
    }
    if motion.tracks.len() > max_tracks {
        errs.push(fail(
            "/motion/tracks".into(),
            format!("{} pistas (máximo {max_tracks})", motion.tracks.len()),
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
        if track.keys.len() < 2 || track.keys.len() > max_keys {
            errs.push(fail(
                at("keys"),
                format!("{} fotogramas clave (de 2 a {max_keys})", track.keys.len()),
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

fn sanitize(svg: &str, profile: Profile, cine: bool) -> Result<String, Vec<ValidationIssue>> {
    let cine = cine && profile.rich();
    let (max_bytes, max_nodes) = match (profile, cine) {
        (Profile::Fragment, _) => (MAX_BYTES, MAX_NODES),
        (Profile::Art, false) => (ART_MAX_BYTES, ART_MAX_NODES),
        (Profile::Assets, false) => (ASSETS_MAX_BYTES, ASSETS_MAX_NODES),
        (Profile::ArtStored, false) => (EXPANDED_MAX_BYTES, EXPANDED_MAX_NODES),
        (Profile::Art, true) => (CINE_ART_MAX_BYTES, CINE_ART_MAX_NODES),
        (Profile::Assets, true) => (CINE_ASSETS_MAX_BYTES, CINE_ASSETS_MAX_NODES),
        (Profile::ArtStored, true) => (CINE_EXPANDED_MAX_BYTES, CINE_EXPANDED_MAX_NODES),
    };
    let mut errs: Vec<ValidationIssue> = Vec::new();
    if svg.len() > max_bytes {
        errs.push(issue(
            format!("dibujo de {} bytes (> {max_bytes})", svg.len()),
            HINT,
        ));
        return Err(errs);
    }
    if cine && svg.matches("<image").count() > MAX_PNG_LAYERS {
        return Err(vec![issue(
            "demasiadas capas PNG",
            "máximo cuatro imágenes por dibujo expandido",
        )]);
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
                push_start(
                    &e, depth, profile, cine, &mut out, &mut nodes, &mut errs, false,
                );
                depth += 1;
            }
            Ok(Event::Empty(e)) => push_start(
                &e, depth, profile, cine, &mut out, &mut nodes, &mut errs, true,
            ),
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
    if cine && out.contains(PNG_PREFIX) && out.len() > max_bytes {
        errs.push(issue(
            format!("el dibujo con PNG normalizado supera {max_bytes} bytes"),
            "reduce la resolución o el área de las capas",
        ));
    }
    if nodes > max_nodes {
        errs.push(issue(format!("{nodes} nodos (> {max_nodes})"), HINT));
    }
    if cine {
        let defined = out.matches("<filter ").count() + out.matches("<filter>").count();
        let used = out.matches(" filter=\"").count();
        if defined > CINE_MAX_FILTERS || used > CINE_MAX_FILTER_USES {
            errs.push(issue(
                format!(
                    "{defined} filtros y {used} usos (máximo {CINE_MAX_FILTERS} y {CINE_MAX_FILTER_USES}): un filtro grande sobre un lienzo de cine es lo más caro de dibujar"
                ),
                "define pocos filtros (desenfoque, brillo, grano, lluvia) y aplícalos a GRUPOS grandes, no a cada pieza",
            ));
        }
    }
    if errs.is_empty() { Ok(out) } else { Err(errs) }
}

#[cfg(test)]
mod art_tests {
    use super::*;

    fn cine_scene(body: &str) -> String {
        let filler = r##"<circle cx="10" cy="10" r="5" fill="#fff"/>"##.repeat(40);
        format!(
            r##"<svg viewBox="0 0 1920 1080"><defs><filter id="glow" x="-20%" y="-20%" width="140%" height="140%"><feGaussianBlur stdDeviation="12" result="b"/><feMerge><feMergeNode in="b"/><feMergeNode in="SourceGraphic"/></feMerge></filter></defs><g id="a">{body}{filler}</g></svg>"##
        )
    }

    #[test]
    fn cinematic_level_admits_bounded_filters_and_blending_but_standard_does_not() {
        let svg = cine_scene(
            r##"<circle cx="900" cy="500" r="80" fill="#ffd23f" filter="url(#glow)" style="mix-blend-mode: screen"/>"##,
        );
        assert!(
            sanitize_art_for(&svg, CANVAS, true).is_ok(),
            "{:?}",
            sanitize_art_for(&svg, CANVAS, true)
        );
        assert!(sanitize_art_for(&svg, CANVAS, false).is_err());
        assert!(sanitize_art(&svg, CANVAS).is_err());
        // Ruido para grano y lluvia, patrones y desplazamiento también.
        let noise = r##"<svg viewBox="0 0 1920 1080"><defs><filter id="grain"><feTurbulence type="fractalNoise" baseFrequency="0.8" numOctaves="3" seed="4"/><feColorMatrix type="saturate" values="0"/></filter><pattern id="rain" width="40" height="80" patternUnits="userSpaceOnUse"><rect width="2" height="30" fill="#9cf"/></pattern></defs><rect width="1920" height="1080" fill="url(#rain)" filter="url(#grain)"/><g id="b">"##.to_string() + &r##"<circle cx="10" cy="10" r="5" fill="#fff"/>"##.repeat(40) + "</g></svg>";
        assert!(sanitize_art_for(&noise, CANVAS, true).is_ok());
    }

    #[test]
    fn cinematic_png_is_bounded_and_normalized() {
        use base64::{Engine, engine::general_purpose::STANDARD};
        let layer = |width| {
            let img = image::RgbaImage::from_pixel(width, 1, image::Rgba([255, 0, 0, 128]));
            let mut data = std::io::Cursor::new(Vec::new());
            img.write_to(&mut data, image::ImageFormat::Png).unwrap();
            format!(
                r#"<image width="200" height="200" href="{PNG_PREFIX}{}"/>"#,
                STANDARD.encode(data.into_inner())
            )
        };
        let valid = layer(1);
        let normalized = sanitize_assets_for(&valid, true).unwrap();
        assert_eq!(sanitize_assets_for(&normalized, true).unwrap(), normalized);
        assert!(sanitize_assets_for(&valid, false).is_err());
        assert!(sanitize_assets_for(&layer(MAX_PNG_EDGE + 1), true).is_err());
        assert!(sanitize_assets_for(&valid.repeat(5), true).is_err());
        for bad in [
            "data:image/svg+xml;base64,AAAA",
            "data:image/png;base64,AAAA",
            "https://example.org/1.png",
            "file:///tmp/x",
        ] {
            assert!(
                sanitize_assets_for(
                    &format!(r#"<image width="1" height="1" href="{bad}"/>"#),
                    true
                )
                .is_err()
            );
        }
    }

    #[test]
    fn cinematic_level_keeps_the_dangerous_things_out() {
        for bad in [
            r##"<filter id="x"><feImage href="http://evil.test/a.png"/></filter>"##,
            r##"<circle cx="1" cy="1" r="5" style="background:url(http://evil.test/a.png)"/>"##,
            r##"<circle cx="1" cy="1" r="5" style="mix-blend-mode: screen; background: red"/>"##,
            r##"<circle cx="1" cy="1" r="5" filter="url(http://evil.test/f.svg#x)"/>"##,
            r##"<filter id="x"><feGaussianBlur stdDeviation="500"/></filter>"##,
            r##"<filter id="x"><feTurbulence baseFrequency="0.5" numOctaves="40"/></filter>"##,
            r##"<filter id="x"><feDisplacementMap scale="9000" in2="SourceGraphic"/></filter>"##,
            r##"<text x="1" y="1">hola</text>"##,
            r##"<animate attributeName="x" values="0;1" dur="1s"/>"##,
            r##"<circle cx="1" cy="1" r="5" onload="alert(1)"/>"##,
        ] {
            let svg = cine_scene(bad);
            assert!(sanitize_art_for(&svg, CANVAS, true).is_err(), "{bad}");
        }
    }

    #[test]
    fn cinematic_level_caps_how_many_filters_a_scene_can_use() {
        let many = (0..30)
            .map(|i| format!(r##"<filter id="f{i}"><feGaussianBlur stdDeviation="2"/></filter>"##))
            .collect::<String>();
        let svg = cine_scene(&many);
        let err = sanitize_art_for(&svg, CANVAS, true).unwrap_err();
        assert!(format!("{err:?}").contains("filtros"), "{err:?}");
    }

    #[test]
    fn cinematic_level_has_larger_size_and_motion_limits() {
        let big = r##"<circle cx="10" cy="10" r="5" fill="#fff"/>"##.repeat(1500);
        let svg = format!(r##"<svg viewBox="0 0 1920 1080"><g id="a">{big}</g></svg>"##);
        assert!(sanitize_art_for(&svg, CANVAS, false).is_err());
        assert!(sanitize_art_for(&svg, CANVAS, true).is_ok());
    }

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
