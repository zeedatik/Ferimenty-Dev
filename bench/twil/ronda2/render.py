#!/usr/bin/env python3
"""Render de la ronda 2 (usar SOLO con los modelos descargados de memoria). Brave headless.
Genera: html/, png/ (nombres reales), ciego/ (nombres con letra aleatoria por prueba), mapeo_ciego.json,
hojas/ (hojas ciegas y hojas finales por prueba + general), solapes.json (cajas objetivas del compilador).
Uso: render.py --tool RUTA/twil-benchtool --res DIR_JSONL [--only-sheets]
"""
import argparse, glob, html as H, json, os, random, re, subprocess, sys, time
HERE = os.path.dirname(os.path.abspath(__file__))
BRAVE = "/Applications/Brave Browser.app/Contents/MacOS/Brave Browser"
PRUEBAS = json.load(open(os.path.join(HERE, "pruebas.json")))["pruebas"]
COND = {"A": "Qwen3-4B · prompt actual", "B": "Qwen3-4B · prompt detallado", "C": "TwIL-8B · prompt actual", "D": "TwIL-8B · prompt detallado"}


def sh(cmd, inp=None, timeout=90):
    return subprocess.run(cmd, input=inp, capture_output=True, text=True, timeout=timeout).stdout


def brave(args):
    subprocess.run([BRAVE, "--headless=new", "--disable-gpu", "--hide-scrollbars", "--no-first-run", "--disable-extensions"] + args,
                   capture_output=True, timeout=120)


def boxes_from_html(h):
    """Cajas del compilador: reparto, props, marcas (x0,y0,x1,y1)."""
    out = []
    for m in re.finditer(r'<g class="k-(\w+)" transform="translate\(([-\d.]+) ([-\d.]+)\) rotate\([-\d.]+\) scale\(([-\d.]+) ([-\d.]+)\)"><use href="[^"]+" x="[-\d.]+" y="[-\d.]+" width="([\d.]+)"', h):
        n, cx, cy, sx, sy, w = m.group(1), *map(float, m.groups()[1:])
        out.append(("cast:" + n, (cx - w * sx / 2, cy - w * sy / 2, cx + w * sx / 2, cy + w * sy / 2)))
    for m in re.finditer(r'<use href="#s\d+-(p|m)-([\w-]+)" x="([-\d.]+)" y="([-\d.]+)" width="([\d.]+)" height="([\d.]+)"', h):
        k, n, x, y, w, hh = m.group(1), m.group(2), *map(float, m.groups()[2:])
        out.append((("prop:" if k == "p" else "mark:") + n, (x, y, x + w, y + hh)))
    return out


def overlaps(items, title_box):
    res = []
    its = [i for i in items if not i[0].startswith("mark:")]
    if title_box: its = its + [("title", title_box)]
    for i in range(len(its)):
        for j in range(i + 1, len(its)):
            (a, A), (b, B) = its[i], its[j]
            ox = min(A[2], B[2]) - max(A[0], B[0]); oy = min(A[3], B[3]) - max(A[1], B[1])
            if ox > 0 and oy > 0:
                fr = ox * oy / min((A[2] - A[0]) * (A[3] - A[1]), (B[2] - B[0]) * (B[3] - B[1]))
                if fr > 0.15: res.append((a, b, round(fr, 2)))
    return res


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--tool", required=True); ap.add_argument("--res", required=True); ap.add_argument("--only-sheets", action="store_true")
    a = ap.parse_args()
    recs = {}
    for f in glob.glob(os.path.join(a.res, "ronda2-v1-*.jsonl")):
        for l in open(f):
            j = json.loads(l)
            if j.get("cond"): recs[(j["cond"], j["test"])] = j
    for d in ("html", "png", "hojas"): os.makedirs(os.path.join(HERE, d), exist_ok=True)
    solapes = {}
    if not a.only_sheets:
        for (c, t), r in sorted(recs.items()):
            p = next(x for x in PRUEBAS if x["id"] == t); asp = p["beat"]["aspecto"]
            h = sh([a.tool, "html"], json.dumps({"spec": r["spec"], "preset": p["estilo"], "aspect": asp, "acento": None}))
            hp = os.path.join(HERE, "html", f"{t}_{c}.html"); open(hp, "w").write(h)
            size = "1080,1920" if asp == "9:16" else "1920,1080"
            png = os.path.join(HERE, "png", f"{t}_{c}.png")
            brave([f"--virtual-time-budget=4000", f"--window-size={size}", f"--screenshot={png}", "file://" + hp])
            inj = h.replace("</body>", "<script>window.__scene.ready.then(()=>{var e=document.createElement('pre');e.id='mj';e.textContent=JSON.stringify(window.__scene.metrics());document.body.appendChild(e)})</script></body>")
            ip = os.path.join(HERE, "html", f"_m_{t}_{c}.html"); open(ip, "w").write(inj)
            dom = sh([BRAVE, "--headless=new", "--disable-gpu", "--virtual-time-budget=4000", f"--window-size={size}", "--dump-dom", "file://" + ip], timeout=120)
            m = re.search(r'<pre id="mj">(.*?)</pre>', dom, re.S)
            met = json.loads(H.unescape(m.group(1))) if m else []
            os.remove(ip)
            tb = next(((x["x"], x["y"], x["x"] + x["w"], x["y"] + x["h"]) for x in met if x["kind"] == "title"), None)
            items = boxes_from_html(h)
            solapes[f"{t}_{c}"] = {"fallback": r["fallback"], "cajas": [(n, [round(v) for v in b]) for n, b in items], "title": [round(v) for v in tb] if tb else None,
                                   "solapes": overlaps(items, tb), "title_overflow": [x for x in met if x["kind"] == "title" and x["sw"] > x["cw"] + 1]}
            print(t, c, "fallback" if r["fallback"] else "ok", solapes[f"{t}_{c}"]["solapes"], flush=True)
        json.dump(solapes, open(os.path.join(HERE, "solapes.json"), "w"), ensure_ascii=False, indent=1)
    def sheet(items, out, w, ch, cols=4):
        """items: [(etiqueta, ruta_png)] en una fila."""
        cells = "".join(f'<div class="c"><div class="l">{H.escape(l)}</div><img src="file://{pth}"></div>' for l, pth in items)
        doc = f'<!doctype html><meta charset="utf-8"><style>body{{margin:0;background:#16181d;font-family:Helvetica,Arial,sans-serif;color:#fff}}.g{{display:grid;grid-template-columns:repeat({cols},{w}px);gap:12px;padding:12px}}.c{{width:{w}px}}.l{{font-size:26px;font-weight:700;padding:4px 0 8px}}img{{width:{w}px;display:block;border-radius:6px}}</style><div class="g">{cells}</div>'
        hp = out + ".html"; open(hp, "w").write(doc)
        brave([f"--virtual-time-budget=3000", f"--window-size={w * cols + 12 * (cols + 1)},{ch}", f"--screenshot={out}", "file://" + hp]); os.remove(hp)
    for p in PRUEBAS:
        t = p["id"]; vert = p["beat"]["aspecto"] == "9:16"; w, ch = (520, 1010) if vert else (700, 520)
        sheet([(f"{c} · {COND[c]}" + (" [FALLBACK]" if recs.get((c, t), {}).get("fallback") else ""), os.path.join(HERE, "png", f"{t}_{c}.png")) for c in "ABCD"],
              os.path.join(HERE, "hojas", f"prueba_{t[1:]}.png"), w, ch)
    # hoja general 7 filas x 4 columnas
    cell = 440; rows = ""
    hdr = "".join(f'<div class="h">{c} · {COND[c]}</div>' for c in "ABCD")
    for p in PRUEBAS:
        t = p["id"]; lab = f'<div class="r"><b>{t}</b> {p["clave"]}<br>{p["estilo"]}<br>{p["beat"]["aspecto"]}<br>dif. {p["dificultad_puntos"]}</div>'
        imgs = "".join(f'<div class="i"><img src="file://{os.path.join(HERE, "png", f"{t}_{c}.png")}">' + ('<span class="fb">FALLBACK</span>' if recs.get((c, t), {}).get("fallback") else "") + "</div>" for c in "ABCD")
        rows += lab + imgs
    doc = f'<!doctype html><meta charset="utf-8"><style>body{{margin:0;background:#16181d;color:#fff;font-family:Helvetica,Arial,sans-serif}}.g{{display:grid;grid-template-columns:150px repeat(4,{cell}px);gap:10px;padding:10px;align-items:center}}.h{{font-size:22px;font-weight:700;text-align:center}}.r{{font-size:20px;line-height:1.3}}.i{{position:relative;height:{cell}px;display:flex;align-items:center;justify-content:center;background:#0c0d10;border-radius:6px}}img{{max-width:{cell}px;max-height:{cell}px}}.fb{{position:absolute;top:6px;left:6px;background:#d62f3c;font-size:16px;font-weight:700;padding:2px 6px;border-radius:4px}}</style><div class="g"><div></div>{hdr}{rows}</div>'
    hp = os.path.join(HERE, "hojas", "_general.html"); open(hp, "w").write(doc)
    W = 150 + 4 * cell + 5 * 10 + 20; Hh = 60 + 7 * (cell + 10) + 40
    brave(["--virtual-time-budget=4000", f"--window-size={W},{Hh}", f"--screenshot={os.path.join(HERE, 'hojas', 'general.png')}", "file://" + hp]); os.remove(hp)
    print("listo")


if __name__ == "__main__":
    main()
