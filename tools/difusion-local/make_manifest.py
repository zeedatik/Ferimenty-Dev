"""Genera sd15-manifest.json (tamaño y SHA-256 de cada archivo fijado en sd15.json) y comprueba las huellas.
Uso: python3 -I make_manifest.py   (requiere red; solo para mantenedores, no se ejecuta al instalar)."""
import hashlib, json, urllib.request
from pathlib import Path

AQUI = Path(__file__).parent
fijado = json.loads((AQUI / "sd15.json").read_text())
repo = "stable-diffusion-v1-5/stable-diffusion-v1-5"
rev = fijado["revision"]
qwen = json.loads((AQUI.parent / "tts-sidecar" / "qwen-manifest.json").read_text())

def get(url):
    with urllib.request.urlopen(url, timeout=120) as r:
        return r.read()

tree = {}
for carpeta in sorted({n.split("/")[0] for n in fijado["files"] if "/" in n} | {""}):
    url = f"https://huggingface.co/api/models/{repo}/tree/{rev}" + (f"/{carpeta}" if carpeta else "")
    for e in json.loads(get(url)):
        if e["type"] == "file":
            tree[e["path"]] = e

files = []
for nombre, esperado in fijado["files"].items():
    e = tree[nombre]
    if "lfs" in e:
        assert e["lfs"]["oid"] == esperado or e["oid"] == esperado, nombre
        sha = e["lfs"]["oid"]
        assert len(esperado) != 64 or esperado == sha, nombre
    else:
        datos = get(f"https://huggingface.co/{repo}/resolve/{rev}/{nombre}")
        blob = hashlib.sha1(f"blob {len(datos)}\0".encode() + datos).hexdigest()
        assert blob == esperado == e["oid"], nombre
        sha = hashlib.sha256(datos).hexdigest()
        assert len(datos) == e["size"], nombre
    files.append({"path": nombre, "size": e["size"], "sha256": sha})

salida = {
    "modelo": {
        "id": "sd15", "etiqueta": "Stable Diffusion 1.5 (fondos locales)",
        "licencia": "CreativeML OpenRAIL-M",
        "origen": f"https://huggingface.co/{repo}",
        "repo": repo, "revision": rev, "files": files,
    },
    "uv": qwen["uv"], "python": qwen["python"], "mlx_audio": "n/a",
}
(AQUI / "sd15-manifest.json").write_text(json.dumps(salida, indent=2) + "\n")
print(sum(f["size"] for f in files) / 1e9, "GB en", len(files), "archivos")
