#!/usr/bin/env python3
"""Comprueba enlaces relativos e IDs entre los documentos del contrato Cloud C1.

Uso: python3 -I scripts/check-doc-links.py
 - Enlaces markdown relativos: el archivo existe (y el ancla `#...` existe en archivos .md).
 - PD-n usados en los documentos estan definidos en CLOUD-C1.md §8.
 - CT-XX-n citados (o rangos CT-XX-a..b) existen en CLOUD-PRUEBAS-ACEPTACION.md.
 - H-nn (dos digitos) citados existen como hallazgo en docs/20. Anclas solo se validan dentro de docs/contratos.
Sale con 1 si algo falla.
"""
import os, re, sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
D = os.path.join(ROOT, "docs")
C = os.path.join(D, "contratos")
FILES = [os.path.join(C, f) for f in (
    "CLOUD-C1.md", "CLOUD-C1-CAMBIOS-REQUERIDOS.md", "CLOUD-C1-PENDIENTES.md", "CLOUD-PRUEBAS-ACEPTACION.md",
    "CAMBIOS-REQUERIDOS-SITIO-PAYPAL.md", "HANDOFF-CODEX-CLOUD.md", "LICENCIAS-FORMATOS.md",
    "cloud-state-machines.md")]
FILES += [os.path.join(C, "cloud-mongo-schemas", "indexes.md")]
FILES += [os.path.join(D, f) for f in ("README.md", "05-modelo-datos-mongodb.md", "06-plan-de-seguridad.md",
    "18-plan-suscripcion-referidos-y-proteccion.md", "19-antiingenieria-inversa-y-mcp.md",
    "20-revision-codex-plan-suscripcion.md", "21-pagos-latam-usa-y-fiscal.md", "22-politica-reembolsos-y-piratería-análisis.md")]
errs = []

def slug(h):
    h = re.sub(r"[`*_]", "", h.strip().lower())
    h = re.sub(r"[^\w\- ]", "", h, flags=re.UNICODE)
    return h.replace(" ", "-")

def anchors(path):
    out = set(); fence = False
    for l in open(path, encoding="utf-8"):
        if l.startswith("```"): fence = not fence
        if not fence and l.startswith("#"): out.add(slug(l.lstrip("#")))
    return out

cache = {}
for f in FILES:
    txt = open(f, encoding="utf-8").read()
    base = os.path.dirname(f)
    body = re.sub(r"```.*?```", "", txt, flags=re.S)
    for m in re.finditer(r"\]\(([^)\s]+)\)", body):
        t = m.group(1)
        if re.match(r"[a-z]+:", t) or t.startswith("#") and False: continue
        path, _, frag = t.partition("#")
        tgt = f if path == "" else os.path.normpath(os.path.join(base, path))
        if not os.path.exists(tgt):
            errs.append("%s: enlace roto -> %s" % (os.path.relpath(f, ROOT), t)); continue
        if frag and tgt.endswith(".md") and f.startswith(C) and not re.fullmatch(r"L\d+(-L\d+)?", frag):
            a = cache.setdefault(tgt, anchors(tgt))
            if frag not in a and slug(frag) not in a:
                errs.append("%s: ancla inexistente -> %s" % (os.path.relpath(f, ROOT), t))

c1 = open(os.path.join(C, "CLOUD-C1.md"), encoding="utf-8").read()
defined_pd = set(re.findall(r"^\| (PD-\d+) \|", c1, re.M))
acc = open(os.path.join(C, "CLOUD-PRUEBAS-ACEPTACION.md"), encoding="utf-8").read()
defined_ct = set(re.findall(r"^\| (CT-[A-Z]+-\d+)(?: \(S\))? \|", acc, re.M))
defined_h = set(re.findall(r"^### (H-\d+)", c1, re.M))
h20 = set(re.findall(r"^### (H-\d+)", open(os.path.join(D, "20-revision-codex-plan-suscripcion.md"), encoding="utf-8").read(), re.M))
for f in FILES:
    txt = open(f, encoding="utf-8").read()
    r = os.path.relpath(f, ROOT)
    for pd in set(re.findall(r"\bPD-\d+\b", txt)):
        if pd not in defined_pd: errs.append("%s: %s no definido en CLOUD-C1 §8" % (r, pd))
    for h in set(re.findall(r"\bH-\d{2}\b", txt)):
        if h not in h20: errs.append("%s: %s no existe en doc 20" % (r, h))
    for m in re.finditer(r"\b(CT-[A-Z]+)-(\d+)(?:\.\.(?:CT-[A-Z]+-)?(\d+))?", txt):
        pre, a, b = m.group(1), int(m.group(2)), m.group(3)
        for n in range(a, int(b) + 1 if b else a + 1):
            if "%s-%d" % (pre, n) not in defined_ct:
                errs.append("%s: %s-%d no existe en CLOUD-PRUEBAS-ACEPTACION" % (r, pre, n))
print("archivos: %d, PD: %d, CT: %d, H en C1: %d" % (len(FILES), len(defined_pd), len(defined_ct), len(defined_h)))
for e in sorted(set(errs)): print("ERROR", e)
print("OK" if not errs else "%d errores" % len(set(errs)))
sys.exit(1 if errs else 0)
