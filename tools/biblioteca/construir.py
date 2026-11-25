#!/usr/bin/env python3
"""Construye la biblioteca de símbolos de Ferimenty (contrato v13) a partir de Tabler Icons.

Entrada: el paquete npm `@tabler/icons` descomprimido (MIT, https://tabler.io/icons) y el glosario español
`tools/biblioteca/glosario-es.txt`. Salida, en `crates/ferimenty-playbook/assets/library/`:
  iconos.json      id, términos principales y alias en español y el SVG original (sin tocar) de cada icono
  embeddings.bin   un vector int8 por icono (nomic-embed-text, calculado aquí, sin red en ejecución)
  TABLER-LICENSE   la licencia MIT del autor

Uso (fuera del árbol, el paquete es un dato no confiable: se lee, no se ejecuta):
  mkdir /tmp/tabler && cd /tmp/tabler && npm pack @tabler/icons && tar xzf *.tgz
  python3 -I tools/biblioteca/construir.py --tabler /tmp/tabler/package [--embeddings]
`--embeddings` llama a Ollama (http://127.0.0.1:11434, modelo nomic-embed-text); sin él solo reescribe iconos.json.
El SVG se guarda tal cual lo publica Tabler: la lista blanca y el estilo los aplica Rust al cargar
(`ferimenty-playbook/src/icons.rs`), de modo que lo que se distribuye siempre pasa por el saneador.
"""
import argparse
import json
import os
import re
import struct
import sys
import urllib.request

AQUI = os.path.dirname(os.path.abspath(__file__))
SALIDA = os.path.join(AQUI, "..", "..", "crates", "ferimenty-playbook", "assets", "library")
MODELO = "nomic-embed-text"


def glosario():
    entradas = {}
    for n, linea in enumerate(open(os.path.join(AQUI, "glosario-es.txt"), encoding="utf-8"), 1):
        linea = linea.strip()
        if not linea or linea.startswith("#"):
            continue
        if "|" not in linea:
            sys.exit(f"glosario-es.txt:{n}: falta «|»")
        nombre, resto = [p.strip() for p in linea.split("|", 1)]
        principal, _, alias = resto.partition(";")
        pr = [t.strip() for t in principal.split(",") if t.strip()]
        al = [t.strip() for t in alias.split(",") if t.strip()]
        if nombre in entradas:  # repetido: se suman términos nuevos
            e = entradas[nombre]
            e["es"] += [t for t in pr if t not in e["es"]]
            e["alias"] += [t for t in al if t not in e["alias"] and t not in e["es"]]
        else:
            entradas[nombre] = {"es": pr, "alias": al}
    return entradas


def minificar(svg):
    svg = re.sub(r"<!--.*?-->", "", svg, flags=re.S)
    svg = re.sub(r">\s+<", "><", svg.strip())
    return re.sub(r"\s+", " ", svg)


def embed(textos):
    out = []
    for i in range(0, len(textos), 32):
        lote = textos[i:i + 32]
        req = urllib.request.Request("http://127.0.0.1:11434/api/embed", method="POST",
                                     data=json.dumps({"model": MODELO, "input": lote}).encode(),
                                     headers={"Content-Type": "application/json"})
        out += json.load(urllib.request.urlopen(req, timeout=300))["embeddings"]
    return out


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--tabler", required=True)
    ap.add_argument("--embeddings", action="store_true")
    a = ap.parse_args()
    meta = json.load(open(os.path.join(a.tabler, "package.json"), encoding="utf-8"))
    entradas = glosario()
    iconos, faltan = [], []
    for nombre, e in entradas.items():
        ruta = os.path.join(a.tabler, "icons", "outline", nombre + ".svg")
        if not os.path.exists(ruta):
            faltan.append(nombre)
            continue
        iconos.append({"id": nombre, "es": e["es"], "alias": e["alias"],
                       "svg": minificar(open(ruta, encoding="utf-8").read())})
    if faltan:
        print(f"{len(faltan)} nombres del glosario no existen en Tabler {meta['version']} y se omiten:", " ".join(faltan))
    iconos.sort(key=lambda i: i["id"])
    os.makedirs(SALIDA, exist_ok=True)
    doc = {"fuente": "Tabler Icons", "version": meta["version"], "licencia": "MIT",
           "autor": "Paweł Kuna", "url": "https://tabler.io/icons",
           "estilo": "outline", "icons": iconos}
    if a.embeddings:
        textos = ["search_document: " + ", ".join(i["es"] + i["alias"]) for i in iconos]
        vecs = embed(textos)
        dim = len(vecs[0])
        with open(os.path.join(SALIDA, "embeddings.bin"), "wb") as f:
            for v in vecs:
                norma = sum(x * x for x in v) ** 0.5 or 1.0
                f.write(struct.pack(f"{dim}b", *[max(-127, min(127, round(x / norma * 127))) for x in v]))
        doc["embedding"] = {"modelo": MODELO, "dim": dim, "n": len(vecs), "tipo": "int8 normalizado (x127)",
                            "prefijo_documento": "search_document: ", "prefijo_consulta": "search_query: "}
    elif os.path.exists(os.path.join(SALIDA, "iconos.json")):
        previo = json.load(open(os.path.join(SALIDA, "iconos.json"), encoding="utf-8"))
        if "embedding" in previo:
            doc["embedding"] = previo["embedding"]
    with open(os.path.join(SALIDA, "iconos.json"), "w", encoding="utf-8") as f:
        json.dump(doc, f, ensure_ascii=False, separators=(",", ":"))
    lic = open(os.path.join(a.tabler, "LICENSE"), encoding="utf-8").read()
    open(os.path.join(SALIDA, "TABLER-LICENSE"), "w", encoding="utf-8").write(lic)
    print(f"{len(iconos)} iconos; {os.path.getsize(os.path.join(SALIDA, 'iconos.json')) // 1024} KiB")


if __name__ == "__main__":
    main()
