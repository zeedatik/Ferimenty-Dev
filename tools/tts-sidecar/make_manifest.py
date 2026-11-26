#!/usr/bin/env python3
"""Genera `qwen-manifest.json`: archivos de los pesos con tamaño y SHA-256, fijados a una revisión.

Uso (con los pesos ya descargados y revisados a mano en DIR):
    python3 -I make_manifest.py REPO REVISION DIR > qwen-manifest.json

Para los archivos LFS comprueba además que el SHA-256 coincide con el `oid` que publica Hugging Face
para esa revisión (así el hash fijado no sale solo de lo descargado). Los archivos pequeños no
LFS (JSON y vocabulario) no tienen SHA-256 publicado: se fijan por la descarga revisada.
"""

import hashlib
import json
import sys
import urllib.request
from pathlib import Path


def sha256(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def main(repo, rev, folder):
    url = f"https://huggingface.co/api/models/{repo}/tree/{rev}?recursive=1"
    with urllib.request.urlopen(url, timeout=60) as r:
        tree = json.load(r)
    files = []
    for entry in sorted((e for e in tree if e["type"] == "file"), key=lambda e: e["path"]):
        path = entry["path"]
        if path in (".gitattributes", "README.md"):
            continue
        local = Path(folder) / path
        digest = sha256(local)
        size = local.stat().st_size
        if size != entry["size"]:
            sys.exit(f"{path}: tamaño distinto del publicado")
        lfs = (entry.get("lfs") or {}).get("oid")
        if lfs and lfs != digest:
            sys.exit(f"{path}: SHA-256 distinto del publicado por Hugging Face")
        files.append({"path": path, "size": size, "sha256": digest, "lfs": bool(lfs)})
    json.dump({"repo": repo, "revision": rev, "files": files}, sys.stdout, indent=2)
    print()


if __name__ == "__main__":
    main(*sys.argv[1:4])
