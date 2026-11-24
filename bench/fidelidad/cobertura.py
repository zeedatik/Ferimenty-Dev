#!/usr/bin/env python3
"""Prototipo del verificador de cobertura (ESCENAS-FIDELIDAD.md §2.3 y §5).

Compara los elementos `requerido` de bench/fidelidad/narraciones.json con la evidencia que una
SceneSpec v1 puede mostrar (reparto, poses, expresiones, props, marcas, plantilla). Las clases que el
esquema v1 no puede expresar (outfit, bg, metaphor, action) se cuentan aparte como no representables:
eso mide el techo del catálogo, no un fallo del modelo.

Uso (solo lectura, sin dependencias):
  python3 -I bench/fidelidad/cobertura.py                      # ronda 4 (escenas ya generadas)
  python3 -I bench/fidelidad/cobertura.py --spec N01 spec.json  # una spec suelta
"""
import json
import os
import sys

AQUI = os.path.dirname(os.path.abspath(__file__))
RONDA4 = os.path.join(AQUI, "..", "twil", "ronda4", "resultados", "ronda4.jsonl")
CATALOGO = os.path.join(AQUI, "..", "..", "crates", "ferimenty-playbook", "assets", "symbols", "catalog.json")
NO_REPRESENTABLES = {"outfit", "bg", "metaphor", "action"}


def dibujable():
    """Valores que el catálogo real puede dibujar hoy (clase:valor)."""
    c = json.load(open(CATALOGO, encoding="utf-8"))
    ok = {f"cast:{k}" for k in c["cast"]} | {f"pose:{k}" for k in c["poses"]}
    ok |= {f"expr:{k}" for k in c["expressions"]} | {f"prop:{k}" for k in c["props"]}
    ok |= {f"mark:{k}" for k in c["marks"]}
    return ok


DIBUJABLE = dibujable()
# beat de la ronda 4 -> narración equivalente de este conjunto
EQUIV = {"t1": "N05", "n6": "N06", "n5": "N07", "n4": "N08"}


def evidencia(spec):
    ev = []
    for c in spec.get("cast", []):
        ev += [f"cast:{c['id']}", f"pose:{c['pose']}", f"expr:{c['expression']}"]
    ev += [f"prop:{p['id']}" for p in spec.get("props", [])]
    ev += [f"mark:{m}" for m in spec.get("marks", [])]
    ev.append(f"template:{spec.get('template')}")
    return ev


def evaluar(narr, spec):
    ev = evidencia(spec)
    res = {"cumplido": [], "ausente": [], "no_representable": []}
    for req in narr["requerido"]:
        puede = [e for e in req["evidencia"]
                 if e in DIBUJABLE or e.startswith("template:")]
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


def main():
    data = json.load(open(os.path.join(AQUI, "narraciones.json"), encoding="utf-8"))
    por_id = {n["id"].split("-")[0]: n for n in data["narraciones"]}
    if len(sys.argv) >= 4 and sys.argv[1] == "--spec":
        spec = json.load(open(sys.argv[3], encoding="utf-8"))
        print(json.dumps(evaluar(por_id[sys.argv[2]], spec), ensure_ascii=False, indent=1))
        return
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
