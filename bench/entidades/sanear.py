"""Saneador estricto de SVG generado por un LLM (entrada NO confiable).

Misma filosofia que `ferimenty-playbook/src/icons.rs::sanitize_icon` (v13): lista blanca de
elementos y atributos con valores validados, rechazo de script, href, style, foreignObject,
entidades, DOCTYPE, CDATA, comentarios e instrucciones de proceso; lo que sobrevive se
vuelve a serializar solo con valores validados. Diferencias propuestas para entidades
(ver docs/contratos/ESTILOS-Y-ENTIDADES.md): viewBox fijo 0 0 128 128, anidacion de <g> hasta 3,
atributo id semantico, 96 nodos en lugar de 64.
"""
import re
import xml.etree.ElementTree as ET

SVG_NS = "{http://www.w3.org/2000/svg}"
VIEWBOX = "0 0 128 128"
MAX_BYTES = 16 * 1024
MAX_NODES = 96
MAX_DEPTH = 3

NUM = r"-?\d+(?:\.\d+)?"
RE_NUM = re.compile("^" + NUM + "$")
RE_HEX = re.compile(r"^#(?:[0-9a-fA-F]{3}|[0-9a-fA-F]{6})$")
RE_ID = re.compile(r"^[a-z][a-z0-9-]{0,31}$")
RE_D = re.compile(r"^[MmLlHhVvCcSsQqTtAaZz0-9eE+\-., ]{1,2000}$")
RE_POINTS = re.compile(r"^(?:" + NUM + r"[ ,]+){3,127}" + NUM + r"$")
RE_TRANSFORM = re.compile(
    r"^(?:\s*(?:translate\(\s*" + NUM + r"(?:[ ,]+" + NUM + r")?\s*\)|rotate\(\s*" + NUM
    + r"(?:[ ,]+" + NUM + r"[ ,]+" + NUM + r")?\s*\)|scale\(\s*" + NUM + r"(?:[ ,]+" + NUM + r")?\s*\))){1,3}\s*$"
)
HOSTILE = re.compile(r"<!|<\?|&|\x00|[\x01-\x08\x0b\x0c\x0e-\x1f]")

PAINT = {"fill", "stroke", "stroke-width", "opacity", "fill-opacity", "stroke-opacity",
         "stroke-linecap", "stroke-linejoin", "fill-rule", "shape-rendering", "transform", "id"}
ALLOWED = {
    "svg": {"viewBox", "xmlns", "width", "height"},
    "g": PAINT,
    "path": PAINT | {"d"},
    "circle": PAINT | {"cx", "cy", "r"},
    "ellipse": PAINT | {"cx", "cy", "rx", "ry"},
    "rect": PAINT | {"x", "y", "width", "height", "rx", "ry"},
    "line": PAINT | {"x1", "y1", "x2", "y2"},
    "polyline": PAINT | {"points"},
    "polygon": PAINT | {"points"},
}
ENUMS = {
    "stroke-linecap": {"butt", "round", "square"},
    "stroke-linejoin": {"miter", "round", "bevel"},
    "fill-rule": {"nonzero", "evenodd"},
    "shape-rendering": {"auto", "crispEdges", "geometricPrecision"},
}
RANGES = {  # nombre -> (min, max)
    "x": (-128, 256), "y": (-128, 256), "cx": (-128, 256), "cy": (-128, 256),
    "x1": (-128, 256), "y1": (-128, 256), "x2": (-128, 256), "y2": (-128, 256),
    "r": (0, 256), "rx": (0, 256), "ry": (0, 256), "width": (0, 256), "height": (0, 256),
    "stroke-width": (0, 32), "opacity": (0, 1), "fill-opacity": (0, 1), "stroke-opacity": (0, 1),
}
DRAWABLE = {"path", "circle", "ellipse", "rect", "line", "polyline", "polygon"}


def _check_attr(tag, name, val, errs, seen_ids):
    if name in ("fill", "stroke"):
        if not (val == "none" or RE_HEX.match(val)):
            errs.append(f"<{tag} {name}=\"{val[:30]}\">: solo `none` o un color hexadecimal (#rrggbb)")
            return None
    elif name in RANGES:
        if not RE_NUM.match(val) or not (RANGES[name][0] <= float(val) <= RANGES[name][1]):
            errs.append(f"<{tag} {name}=\"{val[:30]}\">: numero fuera de rango {RANGES[name]}")
            return None
    elif name in ENUMS:
        if val not in ENUMS[name]:
            errs.append(f"<{tag} {name}=\"{val[:30]}\">: valor no permitido")
            return None
    elif name == "id":
        if not RE_ID.match(val):
            errs.append(f"id=\"{val[:40]}\": use minusculas, digitos y guiones (max. 32)")
            return None
        if val in seen_ids:
            errs.append(f"id=\"{val}\" repetido")
            return None
        seen_ids.add(val)
    elif name == "d":
        if not RE_D.match(val):
            errs.append("<path d>: caracteres o longitud no permitidos")
            return None
    elif name == "points":
        if not RE_POINTS.match(val.strip()):
            errs.append(f"<{tag} points>: lista de numeros invalida")
            return None
    elif name == "transform":
        if not RE_TRANSFORM.match(val):
            errs.append("transform: solo translate, rotate y scale (hasta 3)")
            return None
    return val


def _walk(el, depth, errs, state, out):
    tag = el.tag.replace(SVG_NS, "") if el.tag.startswith(SVG_NS) else None
    if tag is None or tag not in ALLOWED:
        errs.append(f"elemento <{el.tag.split('}')[-1]}> no permitido (use solo g, path, circle, ellipse, rect, line, polyline, polygon)")
        return
    state["nodes"] += 1
    if state["nodes"] > MAX_NODES:
        if not state.get("over"):
            errs.append(f"mas de {MAX_NODES} elementos")
            state["over"] = True
        return
    if el.text and el.text.strip():
        errs.append(f"<{tag}> con texto interior no permitido")
    attrs = []
    for k, v in el.attrib.items():
        if k not in ALLOWED[tag]:
            errs.append(f"atributo `{k.split('}')[-1]}` no permitido en <{tag}>")
            continue
        if tag == "svg":
            continue
        ok = _check_attr(tag, k, v.strip(), errs, state["ids"])
        if ok is not None:
            attrs.append((k, ok))
    if tag in DRAWABLE:
        state["drawables"] += 1
        for k in ("fill", "stroke"):
            v = dict(attrs).get(k)
            if v and v != "none":
                state["colors"].add(v.lower())
    if tag == "g" and depth + 1 > MAX_DEPTH:
        errs.append(f"<g> anidados a mas de {MAX_DEPTH} niveles")
        return
    attr_s = "".join(f' {k}="{v}"' for k, v in attrs)
    kids = list(el)
    if tag == "svg":
        out.append(f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="{VIEWBOX}">')
    elif tag == "g" or kids:
        out.append(f"<{tag}{attr_s}>")
    else:
        out.append(f"<{tag}{attr_s}/>")
    for c in kids:
        if c.tail and c.tail.strip():
            errs.append("texto suelto entre elementos")
        if tag not in ("g", "svg"):
            errs.append(f"<{tag}> no puede tener hijos")
            continue
        _walk(c, depth + 1 if tag == "g" else depth, errs, state, out)
    if tag == "svg":
        out.append("</svg>")
    elif tag == "g" or kids:
        out.append(f"</{tag}>")


def sanitize(text, palette=None):
    """Devuelve (ok, svg_limpio|None, errores, info)."""
    errs = []
    info = {"bytes": len(text.encode("utf-8")), "nodes": 0, "drawables": 0, "colors": 0, "off_palette": 0}
    if info["bytes"] > MAX_BYTES:
        return False, None, [f"mas de {MAX_BYTES} bytes"], info
    if HOSTILE.search(text):
        return False, None, ["contiene DOCTYPE, comentario, CDATA, instruccion de proceso, entidad (&) o caracteres de control"], info
    low = text.lower()
    for bad in ("<script", "href", "foreignobject", "<style", "javascript:", "data:", "<image", "<use"):
        if bad in low:
            errs.append(f"contiene `{bad}` (prohibido)")
    if errs:
        return False, None, errs, info
    try:
        root = ET.fromstring(text)
    except ET.ParseError as e:
        return False, None, [f"XML mal formado: {e}"], info
    if root.tag != SVG_NS + "svg":
        return False, None, ["la raiz debe ser <svg xmlns=\"http://www.w3.org/2000/svg\">"], info
    vb = " ".join(root.attrib.get("viewBox", "").replace(",", " ").split())
    if vb != VIEWBOX:
        errs.append(f"viewBox debe ser exactamente \"{VIEWBOX}\" (recibido \"{vb}\")")
    state = {"nodes": 0, "drawables": 0, "ids": set(), "colors": set()}
    out = []
    _walk(root, 0, errs, state, out)
    info.update(nodes=state["nodes"], drawables=state["drawables"], colors=len(state["colors"]))
    if palette:
        pal = {c.lower() for c in palette}
        info["off_palette"] = len([c for c in state["colors"] if c not in pal])
    info["ids"] = sorted(state["ids"])
    if errs:
        return False, None, errs[:6], info
    return True, "".join(out), [], info
