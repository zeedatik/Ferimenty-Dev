#!/usr/bin/env python3
"""Resume una corrida de run_entidades.py en tablas Markdown.
Uso: python3 bench/entidades/resumen.py [tag_modelo]   (por defecto qwen3_4b-instruct-2507-q4_k_m)
Lee resultados/<tag>/*.json y, si existe, juicio-<tag>.json con la rubrica humana:
  {"libre": {"flat": {"car": "N", ...}, ...}, "plantilla": {...}}   R = reconocible, D = dudoso, N = no reconocible."""
import glob
import json
import os
import sys

AQUI = os.path.dirname(os.path.abspath(__file__))
tag = sys.argv[1] if len(sys.argv) > 1 else "qwen3_4b-instruct-2507-q4_k_m"
rdir = os.path.join(AQUI, "resultados", tag)
juicio = {}
jf = os.path.join(AQUI, f"juicio-{tag}.json")
if os.path.exists(jf):
    juicio = json.load(open(jf))
ESTILOS = ["flat", "pixel", "picto"]


def media(xs):
    return round(sum(xs) / len(xs), 1) if xs else 0


def rub(estrategia, estilo):
    j = juicio.get(estrategia, {}).get(estilo, {})
    c = {"R": 0, "D": 0, "N": 0}
    for v in j.values():
        c[v] += 1
    return c, j


print(f"## Corrida {tag}\n")
print("| Estrategia | Estilo | Válido a la primera | Válido tras reintentos | Intentos medios | Tiempo medio por entidad | Tokens entrada / salida medios | Reconocible / dudoso / no |")
print("|---|---|---|---|---|---|---|---|")
for est in ESTILOS:
    rs = [json.load(open(f)) for f in sorted(glob.glob(f"{rdir}/libre-{est}-*.json"))]
    if rs:
        c, _ = rub("libre", est)
        print(f"| libre | {est} | {sum(r['primera'] for r in rs)}/{len(rs)} | {sum(r['ok'] for r in rs)}/{len(rs)} | {media([len(r['intentos']) for r in rs])} | "
              f"{media([r['seg'] for r in rs])} s | {media([r['tok_in'] for r in rs])} / {media([r['tok_out'] for r in rs])} | {c['R']} / {c['D']} / {c['N']} |")
pl = [json.load(open(f)) for f in sorted(glob.glob(f"{rdir}/plantilla-*.json"))]
for est in ESTILOS:
    if pl:
        valid = sum(1 for r in pl if r.get("render", {}).get(est, {}).get("ok"))
        c, _ = rub("plantilla", est)
        print(f"| plantilla | {est} | {sum(r['primera'] for r in pl)}/{len(pl)} (JSON) · {valid}/{len(pl)} (render) | {sum(r['ok'] for r in pl)}/{len(pl)} | {media([len(r['intentos']) for r in pl])} | "
              f"{media([r['seg'] for r in pl])} s | {media([r['tok_in'] for r in pl])} / {media([r['tok_out'] for r in pl])} | {c['R']} / {c['D']} / {c['N']} |")

print("\n### Detalle por entidad (libre: intentos y causa del primer rechazo)\n")
print("| Entidad | flat | pixel | picto |")
print("|---|---|---|---|")
ents = sorted({os.path.basename(f).split("-", 2)[2][:-5] for f in glob.glob(f"{rdir}/libre-*.json")})
for e in ents:
    row = []
    for est in ESTILOS:
        f = f"{rdir}/libre-{est}-{e}.json"
        if not os.path.exists(f):
            row.append("-")
            continue
        r = json.load(open(f))
        j = juicio.get("libre", {}).get(est, {}).get(e, "?")
        causa = "" if r["primera"] else " (" + (r["intentos"][0]["errores"] or ["?"])[0][:38] + ")"
        row.append(f"{'ok' if r['ok'] else 'FALLO'} en {len(r['intentos'])}, {j}{causa}")
    print(f"| {e} | " + " | ".join(row) + " |")
print("\n### Detalle por entidad (plantilla: elección del LLM)\n")
print("| Entidad | plantilla elegida | intentos | tiempo | reconocible flat / pixel / picto |")
print("|---|---|---|---|---|")
for r in pl:
    s = r.get("seleccion") or {}
    jj = "/".join(juicio.get("plantilla", {}).get(est, {}).get(r["entidad"], "?") for est in ESTILOS)
    print(f"| {r['entidad']} | {s.get('template', '-')} {json.dumps(s.get('params', {}), ensure_ascii=False)[:90]} | {len(r['intentos'])} | {r['seg']} s | {jj} |")
