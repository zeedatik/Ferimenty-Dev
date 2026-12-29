"""Let a local model design a shot, then validate it with the Rust CLI."""
import json
import os
from pathlib import Path
import subprocess
import sys
import urllib.request

examples = Path(__file__).resolve().parent
prompt = """Devuelve únicamente JSON para una toma 3D. El centro es [0,0,0].
X horizontal de -2 a 2, Y vertical de -1 a 1, Z hacia la cámara.
size son semiejes, at centro inicial, to centro final, spin y orbit en grados,
jump altura del arco. Colores hexadecimales #RRGGBB. Usa solo ball y box.
Centra al protagonista en [0,0,0] con semiejes menores de 0.65.
Para evitar recortes deja margen: |Y| + size[1] + jump <= 1.2.
Separa los objetos también a mitad de su viaje. Evita rutas que se cruzan.
No copies las posiciones ni colores del ejemplo de formato:
""" + (examples / "orbit.json").read_text() + "\nIdea: " + " ".join(sys.argv[1:])
payload = dict(model=os.getenv("FERIMENTY_MODEL", "qwen3:4b-instruct-2507-q4_K_M"),
               stream=False, format="json", keep_alive=0, prompt=prompt,
               options=dict(temperature=0, num_ctx=4096, num_predict=1400))
for attempt in range(2):
    with urllib.request.urlopen("http://127.0.0.1:11434/api/generate",
                                json.dumps(payload).encode(), timeout=240) as response:
        scene = json.load(response)["response"].encode()
    result = subprocess.run([os.environ["FERIMENTY_3D_BIN"], "check"], input=scene,
                            capture_output=True, check=False, timeout=300)
    if result.returncode == 0:
        sys.stdout.buffer.write(scene + b"\n")
        break
    payload["prompt"] = prompt + "\nCorrige tu respuesta anterior: " + scene.decode() + "\n" + result.stderr.decode()[:500]
else:
    sys.exit(result.stderr.decode())
