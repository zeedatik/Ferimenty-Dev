"""Descarga explícita de SD 1.5 FP16. Solo se usa al preparar el motor local."""
import hashlib
import json
from pathlib import Path
import subprocess
import sys

def valid(path, expected):
    if not path.is_file():
        return False
    with path.open("rb") as stream:
        if len(expected) == 64:
            return hashlib.file_digest(stream, "sha256").hexdigest() == expected
        data = stream.read()
        return hashlib.sha1(f"blob {len(data)}\0".encode() + data).hexdigest() == expected

def main(root):
    manifest = json.loads(Path(__file__).with_name("sd15.json").read_text())
    repo = "https://huggingface.co/stable-diffusion-v1-5/stable-diffusion-v1-5"
    for name, expected in manifest["files"].items():
        path = root / name
        if valid(path, expected):
            continue
        path.parent.mkdir(parents=True, exist_ok=True)
        tmp = path.with_suffix(path.suffix + ".part")
        print(name, flush=True)
        subprocess.run(["curl", "--proto", "=https", "-fsSL", "--retry", "3", "--connect-timeout", "20",
                        "--max-time", "900", "-o", str(tmp), f"{repo}/resolve/{manifest['revision']}/{name}"], check=True)
        if not valid(tmp, expected):
            raise ValueError(f"Huella incorrecta en {name}")
        tmp.replace(path)
    print("Modelo local verificado.")

if __name__ == "__main__":
    main(Path(sys.argv[1]))
