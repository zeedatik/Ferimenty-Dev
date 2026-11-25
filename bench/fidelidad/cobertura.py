#!/usr/bin/env python3
"""Prototipo del verificador de cobertura (ESCENAS-FIDELIDAD.md §2.3 y §5).

Compara los elementos `requerido` de bench/fidelidad/narraciones.json con la evidencia que una
SceneSpec v1 puede mostrar (reparto, poses, expresiones, props, marcas, plantilla). Las clases que el
esquema v1 no puede expresar (outfit, bg, metaphor, action) se cuentan aparte como no representables:
eso mide el techo del catálogo, no un fallo del modelo.

Uso (solo lectura, sin dependencias):
  python3 -I bench/fidelidad/cobertura.py                       # ronda 4 con el catálogo actual (v10)
  python3 -I bench/fidelidad/cobertura.py --catalogo v1         # línea base: el catálogo anterior a v10 (18/36)
  python3 -I bench/fidelidad/cobertura.py --spec N01 spec.json  # una spec suelta
  python3 -I bench/fidelidad/cobertura.py --dir DIR             # DIR/N01.json ... (specs generadas por el pipeline)
  python3 -I bench/fidelidad/cobertura.py --fixtures            # bench/fidelidad/fixtures/*.json (escritas a mano)

El catálogo v1 se reconstruye quitando de `catalog.json` lo que añadió el contrato v10: los atuendos y las
poses de acción. Así la línea base es reproducible sin tocar git.
"""
import json
import os
import sys

AQUI = os.path.dirname(os.path.abspath(__file__))
RONDA4 = os.path.join(AQUI, "..", "twil", "ronda4", "resultados", "ronda4.jsonl")
CATALOGO = os.path.join(AQUI, "..", "..", "crates", "ferimenty-playbook", "assets", "symbols", "catalog.json")
NO_REPRESENTABLES = {"outfit", "bg", "metaphor", "action"}
LIBRERIA = os.path.join(AQUI, "..", "..", "crates", "ferimenty-playbook", "assets", "library", "iconos.json")
# Conjunto de narraciones: FIDELIDAD_SET=heldout usa narraciones-heldout.json (contrato v13).
CONJUNTO = os.environ.get("FIDELIDAD_SET", "ajuste")
NARRACIONES = os.path.join(AQUI, "narraciones-heldout.json" if CONJUNTO == "heldout" else "narraciones.json")
# Formas de informacion que el contrato v12 si dibuja (plantillas flow-steps, data-figures, compare-split).
ACCIONES_V12 = {"action:dato-n-de-m", "action:pasos-numerados", "action:comparacion"}


POSES_V1 = ["front", "side", "peek", "jump", "slump"]


def dibujable(version="actual"):
    """Valores que el catálogo puede dibujar (clase:valor). `v1` = antes del contrato v10."""
    c = json.load(open(CATALOGO, encoding="utf-8"))
    poses = POSES_V1 if version == "v1" else c["poses"]
    ok = {f"cast:{k}" for k in c["cast"]} | {f"pose:{k}" for k in poses}
    if version != "v1":
        ok |= {f"outfit:{k}" for k in c.get("outfits", {})}
    ok |= {f"expr:{k}" for k in c["expressions"]} | {f"prop:{k}" for k in c["props"]}
    ok |= {f"mark:{k}" for k in c["marks"]}
    ok |= {f"bg:{k}" for k in c.get("backdrops", {})}
    if version != "v1":
        ok |= ACCIONES_V12
    if version != "v1" and "--sin-biblioteca" not in sys.argv and os.path.exists(LIBRERIA):
        ok |= {f"prop:ic-{i['id']}" for i in json.load(open(LIBRERIA, encoding="utf-8"))["icons"]}
    return ok


DIBUJABLE = dibujable("v1" if "--catalogo" in sys.argv and sys.argv[sys.argv.index("--catalogo") + 1] == "v1" else "actual")
# beat de la ronda 4 -> narración equivalente de este conjunto
EQUIV = {"t1": "N05", "n6": "N06", "n5": "N07", "n4": "N08"}


def evidencia(spec):
    ev = []
    for c in spec.get("cast", []):
        ev += [f"cast:{c['id']}", f"pose:{c['pose']}", f"expr:{c['expression']}"]
        if c.get("outfit"):
            ev.append(f"outfit:{c['outfit']}")
    ev += [f"prop:{p['id']}" for p in spec.get("props", [])]
    ev += [f"mark:{m}" for m in spec.get("marks", [])]
    ev.append(f"template:{spec.get('template')}")
    # contrato v12: fondo ambiental, plantillas de informacion y sus iconos
    scene = (spec.get("bg") or {}).get("scene")
    if scene:
        ev.append(f"bg:{scene}")
    fig = spec.get("figures")
    if fig:
        ev += ["action:dato-n-de-m", f"cast:{fig['icon']}", f"prop:{fig['icon']}"]
    paneles = spec.get("panels") or []
    if spec.get("template") == "flow-steps" and len(paneles) >= 2:
        ev.append("action:pasos-numerados")
    if spec.get("template") == "compare-split" and len(paneles) == 2:
        ev.append("action:comparacion")
    for p in paneles:
        if p.get("icon"):
            ev += [f"prop:{p['icon']}", f"cast:{p['icon']}"]
    return ev


def evaluar(narr, spec):
    ev = evidencia(spec)
    res = {"cumplido": [], "ausente": [], "no_representable": []}
    for req in narr["requerido"]:
        puede = [e for e in req["evidencia"]
                 if e in DIBUJABLE or e.startswith("template:")]
        # una evidencia de la biblioteca (prop:ic-*) que no esta en el catalogo no se puede dibujar
        if not puede:
            res["no_representable"].append(req["id"])
            continue
        hits = {e for e in req["evidencia"] if e in ev}
        if req.get("minimo"):
            n = sum(1 for c in spec.get("cast", []) if f"cast:{c['id']}" in req["evidencia"])
            ok = n >= req["minimo"]
        else:
            ok = bool(hits)
        (res["cumplido"] if ok else res["ausente"]).append(req["id"])
    return res


def pose_repetida(spec):
    """Variedad intra-escena: todas las figuras en `front` con la misma expresión."""
    cast = spec.get("cast", [])
    return len(cast) > 0 and all(c["pose"] == "front" for c in cast)


def evaluar_carpeta(por_id, carpeta):
    """Evalúa DIR/N01*.json ... (una spec por narración) y resume por elemento."""
    tot = {"cumplido": 0, "ausente": 0, "no_representable": 0}
    print(f"{'archivo':<26}{'cumplido':>9}{'ausente':>9}{'no repr.':>9}  ausentes / no representables")
    for nombre in sorted(os.listdir(carpeta)):
        if not nombre.endswith(".json"):
            continue
        clave = nombre.split("-")[0].split(".")[0]
        if clave not in por_id:
            continue
        spec = json.load(open(os.path.join(carpeta, nombre), encoding="utf-8"))
        spec = spec.get("spec", spec)
        r = evaluar(por_id[clave], spec)
        for k in tot:
            tot[k] += len(r[k])
        extra = "pose única front" if pose_repetida(spec) else ""
        print(f"{nombre:<26}{len(r['cumplido']):>9}{len(r['ausente']):>9}{len(r['no_representable']):>9}  "
              f"{','.join(r['ausente'])} / {','.join(r['no_representable'])} {extra}")
    n = sum(tot.values())
    repr_ = tot["cumplido"] + tot["ausente"]
    print(f"\nTotal: {tot['cumplido']}/{n} cumplidos; {tot['no_representable']}/{n} no representables; "
          f"{tot['cumplido']}/{repr_} de los representables.")


def main():
    data = json.load(open(NARRACIONES, encoding="utf-8"))
    por_id = {n["id"].split("-")[0]: n for n in data["narraciones"]}
    if len(sys.argv) >= 4 and sys.argv[1] == "--spec":
        spec = json.load(open(sys.argv[3], encoding="utf-8"))
        print(json.dumps(evaluar(por_id[sys.argv[2]], spec), ensure_ascii=False, indent=1))
        return
    for flag, carpeta in (("--dir", None), ("--fixtures", os.path.join(AQUI, "fixtures"))):
        if flag in sys.argv:
            carpeta = carpeta or sys.argv[sys.argv.index(flag) + 1]
            return evaluar_carpeta(por_id, carpeta)
    filas = [json.loads(linea) for linea in open(RONDA4, encoding="utf-8")]
    print(f"{'escena':<20}{'cumplido':>9}{'ausente':>9}{'no repr.':>9}  ausentes / no representables")
    tot = {"cumplido": 0, "ausente": 0, "no_representable": 0}
    for f in filas:
        if "test" not in f or not f.get("spec"):
            continue
        clave = f["test"].split("_")[0]
        if clave not in EQUIV:
            continue
        narr = por_id[EQUIV[clave]]
        r = evaluar(narr, f["spec"])
        for k in tot:
            tot[k] += len(r[k])
        extra = "pose única front" if pose_repetida(f["spec"]) else ""
        print(f"{f['test']:<20}{len(r['cumplido']):>9}{len(r['ausente']):>9}{len(r['no_representable']):>9}  "
              f"{','.join(r['ausente'])} / {','.join(r['no_representable'])} {extra}")
    n = sum(tot.values())
    repr_ = tot["cumplido"] + tot["ausente"]
    print(f"\nTotal: {tot['cumplido']}/{n} cumplidos; {tot['no_representable']}/{n} elementos que el esquema v1 no puede dibujar; "
          f"{tot['cumplido']}/{repr_} de los representables.")


if __name__ == "__main__":
    main()
