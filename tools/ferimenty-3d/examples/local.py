"""Generate a compact scene through local Ollama, without executing model output."""
import json
import urllib.request

payload = dict(model="qwen3:4b-instruct-2507-q4_K_M", stream=False, format="json",
               options=dict(temperature=0, num_ctx=2048, num_predict=160), keep_alive=0,
               prompt='Devuelve solo JSON para una entrega de regalo. Ejemplo {"v":1,"gift":{"left":"#eb7042","right":"#28adab","item":"#ffc540"},"orbit":32}. Usa colores #RRGGBB. El oso izquierdo es violeta, el derecho verde menta, regalo naranja. Cámara gira 22 grados.')
with urllib.request.urlopen("http://127.0.0.1:11434/api/generate",
                            json.dumps(payload).encode(), timeout=180) as response:
    print(json.dumps(json.loads(json.load(response)["response"])))
