#!/usr/bin/env python3
"""Comprueba enlaces relativos e IDs entre los documentos del contrato Cloud C1.

Uso: python3 -I scripts/check-doc-links.py
 - Enlaces markdown relativos: el archivo existe (y el ancla `#...` existe en archivos .md).
 - PD-n usados en los documentos estan definidos en CLOUD-C1.md §8.
 - CT-XX-n citados (o rangos CT-XX-a..b) existen en CLOUD-PRUEBAS-ACEPTACION.md.
 - H-nn (dos digitos) citados existen como hallazgo en docs/20. Anclas solo se validan dentro de docs/contratos.
 - Todos los .md del repositorio (README.md, docs, deploy, services, web, bench, tools, front): enlaces relativos,
   ancla `#...` (slug de GitHub, con sufijo -1, -2 para encabezados repetidos) e imagenes.
 - Todo documento de docs/ y docs/contratos/ esta enlazado desde docs/README.md (salvo ORPHAN_EXCEPTIONS).
Sale con 1 si algo falla.
"""
import os, re, subprocess, sys
from urllib.parse import unquote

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

# Documentos de docs/ y docs/contratos/ que no hace falta enlazar desde docs/README.md, con su motivo.
ORPHAN_EXCEPTIONS = {
    "docs/README.md": "es el propio indice",
}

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
# ---- Parte 2: todos los .md del repositorio -------------------------------------------------------------
def gh_slug(h):
    h = re.sub(r"<[^>]+>", "", h)
    h = re.sub(r"\[([^\]]*)\]\([^)]*\)", r"\1", h)
    h = re.sub(r"[`*]", "", h.strip().lower())
    h = re.sub(r"[^\w\- ]", "", h, flags=re.UNICODE)
    return h.replace(" ", "-")

def gh_anchors(path):
    out = set(); seen = {}; fence = False
    for l in open(path, encoding="utf-8"):
        if l.lstrip().startswith("```"): fence = not fence; continue
        if not fence and re.match(r"#{1,6}\s", l):
            s = gh_slug(l.lstrip("#"))
            n = seen.get(s, 0); seen[s] = n + 1
            out.add(s if n == 0 else "%s-%d" % (s, n))
    return out

def all_md():
    try:
        out = subprocess.run(["git", "ls-files", "-z", "*.md"], cwd=ROOT, capture_output=True, check=True).stdout
        names = [n for n in out.decode("utf-8").split("\0") if n]
    except Exception:
        names = []
        for d, ds, fs in os.walk(ROOT):
            ds[:] = [x for x in ds if x not in (".git", "target", "node_modules")]
            names += [os.path.relpath(os.path.join(d, f), ROOT) for f in fs if f.endswith(".md")]
    return sorted(n for n in names if os.path.exists(os.path.join(ROOT, n)))

MD = all_md()
acache = {}
linked_from_index = set()
index = os.path.join(D, "README.md")
for rel in MD:
    f = os.path.join(ROOT, rel)
    body = re.sub(r"```.*?```", "", open(f, encoding="utf-8").read(), flags=re.S)
    body = re.sub(r"`[^`\n]*`", "", body)
    refs = [m.group(1) for m in re.finditer(r"!?\[[^\]]*\]\(<?([^)\s>]+)>?(?:\s+\"[^\"]*\")?\)", body)]
    refs += [m.group(1) for m in re.finditer(r"^\s*\[[^\]]+\]:\s*(\S+)", body, re.M)]
    for t in refs:
        if re.match(r"[a-zA-Z][a-zA-Z0-9+.-]*:", t): continue
        path, _, frag = t.partition("#")
        tgt = f if path == "" else os.path.normpath(os.path.join(os.path.dirname(f), unquote(path)))
        if not os.path.exists(tgt):
            errs.append("%s: enlace roto -> %s" % (rel, t)); continue
        if f == index and os.path.isfile(tgt): linked_from_index.add(os.path.relpath(tgt, ROOT))
        if frag and tgt.endswith(".md") and not re.fullmatch(r"L\d+(C\d+)?(-L\d+(C\d+)?)?", frag):
            a = acache.setdefault(tgt, gh_anchors(tgt))
            if unquote(frag).lower() not in a:
                errs.append("%s: ancla inexistente -> %s" % (rel, t))

# ---- Parte 3: documentos huerfanos -----------------------------------------------------------------------
orphans = 0
for sub in ("docs", "docs/contratos"):
    for n in sorted(os.listdir(os.path.join(ROOT, sub))):
        rel = "%s/%s" % (sub, n)
        if not n.endswith(".md") or rel in ORPHAN_EXCEPTIONS: continue
        orphans += 1
        if rel not in linked_from_index:
            errs.append("%s: no esta enlazado desde docs/README.md" % rel)

print("md revisados: %d, documentos de docs/ y docs/contratos/ exigidos en el indice: %d" % (len(MD), orphans))
print("archivos: %d, PD: %d, CT: %d, H en C1: %d" % (len(FILES), len(defined_pd), len(defined_ct), len(defined_h)))
for e in sorted(set(errs)): print("ERROR", e)
print("OK" if not errs else "%d errores" % len(set(errs)))
sys.exit(1 if errs else 0)
