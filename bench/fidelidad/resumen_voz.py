#!/usr/bin/env python3
"""Resumen de medir_voz.sh: por brazo, cuántos guiones traen marcas `[voz …]`, cuántos turnos y si conservan el sujeto.
Uso: python3 -I bench/fidelidad/resumen_voz.py pruebas/voz FIXTURE brazo [brazo ...]"""
import json
import pathlib
import re
import sys
import unicodedata

raiz = pathlib.Path(sys.argv[1])
meta = json.loads(pathlib.Path(sys.argv[2]).read_text())["meta"]
brazos = sys.argv[3:]


def plano(t):
    return "".join(c for c in unicodedata.normalize("NFD", t.lower()) if unicodedata.category(c) != "Mn")


def guion(arm, caso):
    log = raiz / arm / caso / "salida.log"
    if not log.exists():
        return None
    for linea in log.read_text(errors="replace").splitlines():
        if linea.startswith("Evidencia"):
            ev = pathlib.Path(linea.split(": ", 1)[1].strip())
            f = ev / f"{caso}-low-guion.json"
            return json.loads(f.read_text())["texto"] if f.exists() else None
    return None


print("| brazo | guiones | con marcas [voz …] | turnos de voz (media) | conservan el sujeto | palabras (media) |")
print("|---|---|---|---|---|---|")
for arm in brazos:
    textos = {c: guion(arm, c) for c in meta}
    textos = {c: t for c, t in textos.items() if t}
    if not textos:
        continue
    marcas = {c: len(re.findall(r"\[voz (?:femenina|masculina)\s*:", t)) for c, t in textos.items()}
    con = [c for c, n in marcas.items() if n]
    sujeto = sum(1 for c, t in textos.items() if plano(meta[c]["sujeto"]).split()[0] in plano(t))
    palabras = sum(len(t.split()) for t in textos.values()) / len(textos)
    print(f"| {arm} | {len(textos)} | {len(con)}/{len(textos)} ({', '.join(con) or '-'}) | {sum(marcas.values()) / len(textos):.1f} | {sujeto}/{len(textos)} | {palabras:.0f} |")
