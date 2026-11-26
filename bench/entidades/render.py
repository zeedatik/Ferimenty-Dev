"""Render con Chromium real (Brave headless): comprobacion de lienzo vacio, PNG y hojas de contacto.
El SVG que llega aqui YA paso por el saneador; la pagina anfitriona lleva CSP cerrada
(default-src 'none'; style-src 'unsafe-inline'; script-src por hash) como la escena."""
import base64
import hashlib
import json
import os
import subprocess
import tempfile

BRAVE = os.environ.get("FERIMENTY_CHROMIUM", "/Applications/Brave Browser.app/Contents/MacOS/Brave Browser")
BG = "#eef1f5"
MEASURE_JS = ("var s=document.querySelector('svg');var b=s.getBBox();var n=s.querySelectorAll('rect,circle,ellipse,path,line,polygon,polyline').length;"
              "document.title=JSON.stringify({x:b.x,y:b.y,w:b.width,h:b.height,n:n});")


def _csp(js):
    h = base64.b64encode(hashlib.sha256(js.encode()).digest()).decode() if js else ""
    s = "default-src 'none'; style-src 'unsafe-inline'; img-src data:"
    return s + (f"; script-src 'sha256-{h}'" if js else "")


def _run(args, tmpdir, html):
    p = os.path.join(tmpdir, "p.html")
    open(p, "w").write(html)
    cmd = [BRAVE, "--headless=new", "--disable-gpu", "--hide-scrollbars", "--no-first-run", "--disable-extensions"] + args + ["file://" + p]
    return subprocess.run(cmd, capture_output=True, text=True, timeout=60)


def measure(svg):
    """Devuelve {x,y,w,h,n} del contenido dibujado segun Chromium."""
    html = (f'<!doctype html><meta charset=utf-8><meta http-equiv="Content-Security-Policy" content="{_csp(MEASURE_JS)}">'
            f'<body style="margin:0"><div style="width:256px;height:256px">{svg}</div><script>{MEASURE_JS}</script>')
    with tempfile.TemporaryDirectory() as d:
        r = _run(["--dump-dom"], d, html)
    t = r.stdout.split("<title>")[1].split("</title>")[0]
    return json.loads(t.replace("&quot;", '"'))


def empty_reason(m):
    """None si el lienzo parece dibujado; si no, el motivo (se devuelve al LLM como retroalimentacion)."""
    if m["n"] < 2:  # el pixel agrupa celdas del mismo color en un solo path (un pino pixel = 2 paths)
        return f"el render tiene solo {m['n']} formas visibles; dibuja la entidad completa"
    if m["w"] * m["h"] < 0.06 * 128 * 128:
        return "la figura ocupa menos del 6 % del lienzo; hazla mas grande (al menos la mitad del lienzo)"
    if m["x"] < -10 or m["y"] < -10 or m["x"] + m["w"] > 138 or m["y"] + m["h"] > 138:
        return "la figura se sale del lienzo 0..128; mantenla dentro"
    return None


def style_css(style):
    return "svg{shape-rendering:crispEdges}" if style == "pixel" else ""


def png(svg, out, style, size=256):
    html = (f'<!doctype html><meta charset=utf-8><meta http-equiv="Content-Security-Policy" content="{_csp("")}">'
            f'<style>body{{margin:0;background:{BG}}}svg{{display:block;width:{size}px;height:{size}px}}{style_css(style)}</style>{svg}')
    with tempfile.TemporaryDirectory() as d:
        _run([f"--screenshot={out}", f"--window-size={size},{size}"], d, html)


def sheet(tiles, out, cols=7, tile=230):
    """tiles: lista de (etiqueta, svg|None, style, estado). Rejilla con titulos."""
    rows = (len(tiles) + cols - 1) // cols
    cells = []
    for label, svg, style, state in tiles:
        body = svg if svg else '<div class="x">SIN SVG VALIDO</div>'
        cells.append(f'<div class="t"><div class="s {"pix" if style == "pixel" else ""}">{body}</div><div class="l">{label}</div><div class="e">{state}</div></div>')
    html = (f'<!doctype html><meta charset=utf-8><meta http-equiv="Content-Security-Policy" content="{_csp("")}">'
            f'<style>body{{margin:0;background:#222;font:12px/1.3 -apple-system,Helvetica,sans-serif;color:#eee}}'
            f'.g{{display:grid;grid-template-columns:repeat({cols},{tile}px);gap:6px;padding:6px}}'
            f'.t{{background:#333;padding:4px}}.s{{background:{BG};width:{tile}px;height:{tile}px}}.s svg{{width:{tile}px;height:{tile}px;display:block}}'
            f'.pix svg{{shape-rendering:crispEdges}}.x{{color:#a00;padding:90px 20px;text-align:center;font-weight:bold}}'
            f'.l{{font-weight:bold;padding-top:3px}}.e{{color:#9ad}}</style><div class="g">{"".join(cells)}</div>')
    w, h = cols * (tile + 6) + 6, rows * (tile + 46) + 12
    with tempfile.TemporaryDirectory() as d:
        _run([f"--screenshot={out}", f"--window-size={w},{h}"], d, html)
