# tts-sidecar: contrato HTTP del TTS local

Servicio que `ferimenty-adapter-tts-http` consume (docs/14 §6.4, capa 2). [`server.py`](server.py) implementa una voz sintética en español con eSpeak NG, identificada como `espeak-es`. Acepta voz instalada `espeak-es` o `default` e idiomas `es` y sus variantes regionales. El modelo de clonación de voz requiere otro backend que cumpla este contrato.

El servicio escucha en `127.0.0.1:8765` por defecto. El perfil [Docker](../../docs/16-docker-vps.md) lo limita a una red privada sin un puerto publicado. Para arrancarlo en un sistema con `python3` y `espeak-ng`, ejecuta `python3 tools/tts-sidecar/server.py`.

Cliente: `HttpTts::new(HttpTtsConfig::new("http://127.0.0.1:8765"))` (`model_label` entra en `version()`
y, por tanto, en el `audio_input_hash`: cambia la etiqueta al cambiar de modelo o de pesos).

## `POST /synthesize`

Petición (`Content-Type: application/json`, UTF-8):

```json
{
  "text": "El hábito dibuja el camino sin que lo notes.",
  "language": "es",
  "voice": { "kind": "builtin", "id": "ana" }
}
```

`voice` es una de estas formas (mapa de `domain::VoiceRef`):

| `kind` | Campos | Significado |
|---|---|---|
| `builtin` | `id` | Voz incluida con el sidecar (la que devuelve `/voices`). `"default"` = la del idioma. |
| `sample` | `path` | Ruta de una muestra de referencia (clonación). El sidecar es local y comparte disco; la ruta llega tal cual la guarda el proyecto. La capa de consentimiento (fuera del núcleo) decide cuándo se usa. |

Respuesta `200`: cuerpo **WAV** (`Content-Type: audio/wav`), PCM, mono, cualquier frecuencia (el cliente mide
la duración real en el archivo y la devuelve; no confía en cabeceras). Texto vacío no se envía: el cliente
escribe 1.5 s de silencio por su cuenta.

Errores: `4xx` (petición inválida, voz desconocida, muestra ilegible) = no reintentable; `429` y `5xx` = el
cliente los marca reintentables; cuerpo de error en texto o JSON corto (se recortan 200 caracteres en el mensaje).
Una respuesta `200` que no sea un WAV válido es un error no reintentable.

## `GET /voices`

```json
{ "voices": [ { "id": "ana", "nombre": "Ana", "idioma": "es-MX", "tipo": "builtin" } ] }
```

`tipo`: `builtin` (o `sample` si el sidecar guarda voces clonadas). Debe haber al menos una voz.

## Esqueleto mínimo (Python, sin modelo; para pruebas manuales)

```python
# python3 server.py  -> http://127.0.0.1:8765 ; devuelve un tono de 1 s por cada petición
import io, json, math, struct, wave
from http.server import BaseHTTPRequestHandler, HTTPServer

def tone(seconds=1.0, rate=22050):
    buf = io.BytesIO()
    with wave.open(buf, "wb") as w:
        w.setnchannels(1); w.setsampwidth(2); w.setframerate(rate)
        w.writeframes(b"".join(struct.pack("<h", int(8000 * math.sin(i * 0.05))) for i in range(int(rate * seconds))))
    return buf.getvalue()

class H(BaseHTTPRequestHandler):
    def _send(self, code, body, ctype):
        self.send_response(code); self.send_header("Content-Type", ctype)
        self.send_header("Content-Length", str(len(body))); self.end_headers(); self.wfile.write(body)
    def do_GET(self):
        if self.path == "/voices":
            self._send(200, json.dumps({"voices": [{"id": "demo", "nombre": "Demo", "idioma": "es", "tipo": "builtin"}]}).encode(), "application/json")
        else:
            self._send(404, b"not found", "text/plain")
    def do_POST(self):
        if self.path != "/synthesize":
            return self._send(404, b"not found", "text/plain")
        req = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        self._send(200, tone(max(0.5, len(req["text"].split()) / 2.7)), "audio/wav")

HTTPServer(("127.0.0.1", 8765), H).serve_forever()
```

## Ampliación aditiva (contrato v14)

- `GET /capabilities` → `{"engine","model","model_version","cloning":true,"min_sample_s":3,"max_sample_s":60,"sample_rate":24000}`. Si falta, el cliente no asume réplica.
- `GET /voices` puede traer `calidad` (`alta`|`baja`), `genero` (`f`|`m`) y `tipo: "sample"` para voces replicadas.
- `POST /synthesize` acepta `voice.kind = "sample"` con `path` **dentro** del almacén de voces (otra ruta: `400`) o `builtin` con el id de una voz replicada.
- Implementación de referencia: [`qwen_server.py`](qwen_server.py) (Qwen3-TTS sobre MLX), con `qwen-manifest.json` (pesos con hash), `requirements-mlx.lock` (dependencias con hash), `voices/` (voces incluidas), `design_voices.py` y `make_manifest.py`. Decisión y mediciones: [VOZ-QWEN-TTS](../../docs/contratos/VOZ-QWEN-TTS.md).

## Pendiente (fuera de este slice)

- Modelo real con clonación a partir de `sample` y validación de consentimiento (docs/12, docs/09).
- Variante en proceso con ONNX si supera la A/B de docs/12 §6.
