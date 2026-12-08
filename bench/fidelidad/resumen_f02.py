#!/usr/bin/env python3
"""Resumen automático de F0.2 por brazo. Mide lo que se puede contar sin mirar el dibujo; el reconocimiento
sin título lo juzga una persona. Uso: python3 -I bench/fidelidad/resumen_f02.py pruebas/fidelidad-f02 [brazo ...]"""
import json
import pathlib
import sys
import unicodedata

raiz = pathlib.Path(sys.argv[1])
import os
fixture = json.loads(pathlib.Path(os.environ.get("FIXTURE", "bench/fidelidad/fixtures/f02-sujetos-nuevos.json")).read_text())["meta"]


def plano(texto):
    return "".join(c for c in unicodedata.normalize("NFD", texto.lower()) if unicodedata.category(c) != "Mn")


def evidencia(carpeta):
    log = (carpeta / "salida.log")
    if not log.exists():
        return None
    for linea in log.read_text(errors="replace").splitlines():
        if linea.startswith("Evidencia"):
            return pathlib.Path(linea.split(": ", 1)[1].strip())
    return None


def planos(arm, caso):
    ev = evidencia(raiz / arm / caso)
    if ev is None:
        return None
    ficheros = list(ev.glob(f"{caso}-low.json"))
    if not ficheros:
        return None
    proyecto = json.loads(ficheros[0].read_text())
    sujeto = plano(fixture[caso]["sujeto"])
    salida = []
    for beat in proyecto["beats"]:
        e = beat.get("escena") or {}
        d = e.get("direction") or {}
        spec = e.get("spec") or {}
        avisos = [w["code"] for w in (e.get("informe") or {}).get("warnings", [])]
        narracion = plano(beat.get("narracion") or beat.get("texto") or json.dumps(beat, ensure_ascii=False))
        salida.append({
            "sujeto_en_texto": sujeto in narracion,
            "clase": (d.get("subject") or {}).get("class"),
            "subject_declarado": bool(d.get("subject")),
            "resuelto_por": (spec.get("resolution") or {}).get("resolved_by"),
            "persona": bool(spec.get("cast")),
            "vacio": not (spec.get("cast") or spec.get("props") or spec.get("fragment") or spec.get("html")),
            "avisos": avisos,
        })
    return salida


brazos = sys.argv[2:] or sorted(p.name for p in raiz.iterdir() if p.is_dir())
print("| brazo | casos | planos | sujeto en el texto | clase emitida | plantilla o catálogo | marcador | persona en caso no humano | vacío | subject_missing | empty_frame |")
print("|---|---|---|---|---|---|---|---|---|---|---|")
for arm in brazos:
    casos = [c for c in fixture if (raiz / arm / c).exists()]
    todos = []
    for c in casos:
        p = planos(arm, c)
        if p:
            todos += p
    n = len(todos)
    if not n:
        continue
    cuenta = lambda f: sum(1 for x in todos if f(x))
    pct = lambda k: f"{k}/{n} ({100 * k // n} %)"
    print(f"| {arm} | {len(casos)} | {n} | {pct(cuenta(lambda x: x['sujeto_en_texto']))} | {pct(cuenta(lambda x: x['clase']))} | "
          f"{pct(cuenta(lambda x: x['resuelto_por'] in ('template', 'catalog')))} | {pct(cuenta(lambda x: x['resuelto_por'] == 'placeholder'))} | "
          f"{pct(cuenta(lambda x: x['persona']))} | {pct(cuenta(lambda x: x['vacio']))} | "
          f"{pct(cuenta(lambda x: 'subject_missing' in x['avisos']))} | {pct(cuenta(lambda x: 'empty_frame' in x['avisos']))} |")
