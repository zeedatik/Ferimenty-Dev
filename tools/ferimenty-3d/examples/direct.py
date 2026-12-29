"""Append a performance to the garden example. The model controls gestures only."""
import json
import os
from pathlib import Path
import subprocess
import sys
import urllib.request

story = json.loads(Path(__file__).with_name('garden.json').read_text())
gesture = {
    "type": "object", "additionalProperties": False,
    "properties": {
        "part": {"enum": ["head", "arm", "bloom", "plant"]},
        "axis": {"enum": ["x", "y", "z"]},
        "degrees": {"type": "integer", "minimum": 5, "maximum": 25},
        "cycles": {"type": "integer", "minimum": 1, "maximum": 3}
    },
    "required": ["part", "axis", "degrees", "cycles"]
}
prompt = """El robot acaba de regar una flor. Dirige un gesto final.
head=cabeza, arm=brazo libre, bloom=flor, plant=planta completa.
x=asentir, y=negar, z=balancear o saludar. degrees es amplitud y cycles repeticiones.
Devuelve solo JSON para esta instrucción: """ + ' '.join(sys.argv[1:])
payload = dict(model=os.getenv('FERIMENTY_MODEL', 'qwen3:4b-instruct-2507-q4_K_M'),
               prompt=prompt, stream=False, keep_alive=0, format=gesture,
               options=dict(temperature=0, num_ctx=2048, num_predict=120))
with urllib.request.urlopen('http://127.0.0.1:11434/api/generate',
                            json.dumps(payload).encode(), timeout=180) as response:
    g = json.loads(json.load(response)['response'])
if (g['part'] not in gesture['properties']['part']['enum'] or
        g['axis'] not in ['x','y','z'] or type(g['degrees']) is not int or
        not 5 <= g['degrees'] <= 25 or type(g['cycles']) is not int or
        not 1 <= g['cycles'] <= 3):
    sys.exit('Gesto inválido')
swing = [g['degrees'] if a == g['axis'] else 0 for a in 'xyz']
story['shots'].append(dict(weight=1.7, changes=[
    dict(id=g['part'], swing=swing, cycles=g['cycles'])]))
data = json.dumps(story).encode()
subprocess.run([os.environ['FERIMENTY_3D_BIN'], 'check'], input=data,
               stdout=subprocess.DEVNULL, check=True, timeout=300)
print(json.dumps(g), file=sys.stderr)
sys.stdout.buffer.write(data)
