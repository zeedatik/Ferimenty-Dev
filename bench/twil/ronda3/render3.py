#!/usr/bin/env python3
"""Render ronda 3 (Brave headless; usar solo con Qwen descargado). Uso: render3.py --tool RUTA/twil-benchtool"""
import argparse, html as H, json, os, subprocess, sys
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "ronda2"))
import render as R
D = json.load(open(os.path.join(HERE, "pruebas.json")))
ap = argparse.ArgumentParser(); ap.add_argument("--tool", required=True); a = ap.parse_args()
recs = {}
for l in open(os.path.join(HERE, "resultados", "ronda3.jsonl")):
    j = json.loads(l)
    if j.get("test"): recs[j["test"]] = j
sol = {}
for t in D["pruebas"]:
    asp = t["beat"]["aspecto"]; size = "1080,1920" if asp == "9:16" else "1920,1080"
    for st in D["estilos"]:
        k = f"{t['id']}_{st}"; r = recs[k]
        h = R.sh([a.tool, "html"], json.dumps({"spec": r["spec"], "preset": st, "aspect": asp, "acento": None}))
        hp = f"/private/tmp/r3_{k}.html"; open(hp, "w").write(h)
        R.brave(["--virtual-time-budget=4000", f"--window-size={size}", f"--screenshot={os.path.join(HERE, 'png', k + '.png')}", "file://" + hp]); os.remove(hp)
        sol[k] = R.overlaps(R.boxes_from_html(h), None)
json.dump(sol, open(os.path.join(HERE, "solapes.json"), "w"), indent=1)
css = "body{margin:0;background:#16181d;font-family:Helvetica,Arial,sans-serif;color:#fff}.l{font-size:24px;font-weight:700;padding:4px 0 8px}img{display:block;border-radius:6px}"
def sheet(cells, out, w, W, Hh, cols):
    body = "".join(f'<div style="width:{w}px"><div class="l">{H.escape(l)}</div><img style="width:{w}px" src="file://{p}"></div>' for l, p in cells)
    doc = f'<!doctype html><meta charset="utf-8"><style>{css}.g{{display:grid;grid-template-columns:repeat({cols},{w}px);gap:12px;padding:12px}}</style><div class="g">{body}</div>'
    hp = out + ".html"; open(hp, "w").write(doc)
    R.brave(["--virtual-time-budget=3000", f"--window-size={W},{Hh}", f"--screenshot={out}", "file://" + hp]); os.remove(hp)
for t in D["pruebas"]:
    vert = t["beat"]["aspecto"] == "9:16"; w = 500 if vert else 640
    cells = [(f"{t['id']} {t['nivel']} · {st}" + (" [FALLBACK]" if recs[f"{t['id']}_{st}"]["fallback"] else ""), os.path.join(HERE, "png", f"{t['id']}_{st}.png")) for st in D["estilos"]]
    sheet(cells, os.path.join(HERE, "hojas", f"prueba_{t['id'][1:]}.png"), w, 4 * w + 60, (960 if vert else 420) // 1 + 70, 4)
# general: 3 filas x 4 columnas
cell = 460; hdr = "".join(f'<div class="h">{st}</div>' for st in D["estilos"]); rows = ""
for t in D["pruebas"]:
    rows += f'<div class="r"><b>{t["id"]}</b><br>{t["nivel"]}<br>{t["beat"]["aspecto"]}</div>'
    for st in D["estilos"]:
        k = f"{t['id']}_{st}"; fb = '<span class="fb">FALLBACK</span>' if recs[k]["fallback"] else ""
        rows += f'<div class="i"><img src="file://{os.path.join(HERE, "png", k + ".png")}">{fb}</div>'
doc = f'<!doctype html><meta charset="utf-8"><style>{css}.g{{display:grid;grid-template-columns:110px repeat(4,{cell}px);gap:10px;padding:10px;align-items:center}}.h{{font-size:24px;font-weight:700;text-align:center}}.r{{font-size:22px;line-height:1.4}}.i{{position:relative;height:{cell}px;display:flex;align-items:center;justify-content:center;background:#0c0d10;border-radius:6px}}.i img{{max-width:{cell}px;max-height:{cell}px}}.fb{{position:absolute;top:6px;left:6px;background:#d62f3c;font-size:16px;font-weight:700;padding:2px 6px;border-radius:4px}}</style><div class="g"><div></div>{hdr}{rows}</div>'
hp = os.path.join(HERE, "hojas", "_g.html"); open(hp, "w").write(doc)
R.brave(["--virtual-time-budget=4000", f"--window-size={110 + 4 * cell + 5 * 10 + 20},{60 + 3 * (cell + 10) + 40}", f"--screenshot={os.path.join(HERE, 'hojas', 'general.png')}", "file://" + hp]); os.remove(hp)
print("listo")
