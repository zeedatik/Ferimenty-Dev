# Voz de calidad con Qwen3-TTS: decisión, alternativas y riesgos

Estado: implementado y medido en macOS arm64 (contrato [v14](CAMBIO-14.md)). Windows y Linux: diseñado, **sin probar**. Investigación y mediciones del 2026-11-24 y 2026-11-25. No se puede escuchar el audio desde el entorno de desarrollo: la calidad perceptiva (naturalidad, acento, parecido de la réplica) **no está verificada por oído**; solo hay métricas objetivas.

## Decisión

Qwen3-TTS 0.6B Base cuantizado a 8 bits, ejecutado con MLX en un sidecar de Python aislado que la app descarga, arranca y detiene.

| Pieza | Elección | Versión fijada |
| --- | --- | --- |
| Modelo | `mlx-community/Qwen3-TTS-12Hz-0.6B-Base-8bit` (conversión MLX del modelo `Qwen/Qwen3-TTS-12Hz-0.6B-Base`) | revisión `50f45ef0047cde7e84c2ef04326acb8ada2436a7`; 12 archivos con SHA-256 en `tools/tts-sidecar/qwen-manifest.json` |
| Ejecución | MLX (`mlx` 0.32.4) con `mlx-audio` 0.6.5 | `tools/tts-sidecar/requirements-mlx.lock` (42 paquetes con hashes, solo ruedas binarias, nada posterior al 2026-11-09) |
| Entorno | Python 3.12 gestionado por `uv` 0.13.7 (SHA-256 fijado) en `~/Library/Application Support/Ferimenty/voice-runtime/` | `uv venv` + `uv pip install --require-hashes --no-deps --only-binary :all:` |
| Pesos | `~/Library/Application Support/Ferimenty/models/qwen3-tts-0.6b-base-8bit/` | descarga reanudable con verificación SHA-256 por archivo; tamaño total 1,99 GB (el modelo 1,30 GB y el decodificador de audio 0,68 GB) |
| Servicio | `tools/tts-sidecar/qwen_server.py`, HTTP en `127.0.0.1`, puerto efímero | arrancado por `QwenTts` (crate `ferimenty-adapter-tts-http`); se detiene al descargar el turno, tras 120 s sin uso o si muere la app |

### Voces incluidas

Una femenina («Lucía», `qwen-es-f`) y una masculina («Mateo», `qwen-es-m`), español neutro de México. No se copió ninguna voz: se **diseñaron** con Qwen3-TTS VoiceDesign (1,7B, 4 bits, `Qwen/…-VoiceDesign`, Apache-2.0) a partir de una descripción de texto, y el audio de ~17 s resultante (producción del propio modelo) es la referencia que Base usa para hablar. Script reproducible: `tools/tts-sidecar/design_voices.py` (semillas 1 a 3; se eligieron `qwen-es-f` semilla 2 y `qwen-es-m` semilla 1 por métricas objetivas: ritmo de 13 caracteres por segundo, f0 de 203 Hz y 140 Hz, silencio máximo de 0,7 y 1,1 s). Los nombres «Lucía» y «Mateo» son rótulos inventados, no personas. Atribución de licencias en [12](../12-voces-incluidas.md).

### Réplica de voz

Con la muestra normalizada (WAV mono, 24 kHz, hasta 30 s) el modelo calcula el embedding de locutor y habla con él (modo x-vector). El modo ICL (referencia más transcripción) clona algo mejor en teoría pero pesa unos 2 GB más y tarda el doble: el sidecar solo lo activa con 16 GB de RAM o más (`--icl auto`). En esta Mac de 8 GB siempre va en x-vector. Medido: [similitud de locutor](#similitud-de-locutor).

## Investigación verificada

| Dato | Hallazgo | Fuente (consultada el 2026-11-24) |
| --- | --- | --- |
| Licencia del código | Apache-2.0 | repositorio `QwenLM/Qwen3-TTS` (GitHub) |
| Licencia de los pesos | Apache-2.0 (ficha del modelo `Qwen/Qwen3-TTS-12Hz-0.6B-Base` y de las conversiones `mlx-community`, campo `license: apache-2.0` de la API de Hugging Face) | huggingface.co/api/models/… |
| Variantes | Base 0,6B y 1,7B (réplica con ~3 s), CustomVoice 0,6B y 1,7B (9 timbres), VoiceDesign 1,7B (voz desde texto) y un tokenizador de voz de 12 Hz | README de `QwenLM/Qwen3-TTS` |
| Idiomas | 10: chino, inglés, japonés, coreano, alemán, francés, ruso, portugués, **español** e italiano | README de `QwenLM/Qwen3-TTS` |
| MLX en Apple Silicon | `mlx-audio` (MIT) 0.6.5 incluye `qwen3_tts` (Base, CustomVoice, VoiceDesign, réplica con `ref_audio`). Requiere Python 3.11 o superior | pypi.org/project/mlx-audio; código instalado y leído |
| Dependencias de `mlx-audio` | `mlx`, `transformers`, `huggingface_hub`, `numpy`, `scipy`, `sentencepiece`, `miniaudio`, `sounddevice`; **sin PyTorch** (42 paquetes en total) | `Requires-Dist` de PyPI y el lock generado |
| Otras vías en Rust | `qwen_tts` 0.1.1 (Candle, `--device metal`) y `any-tts` 0.1.2 (Candle, característica `metal`) en crates.io; un port llamado Crane no apareció en la búsqueda | docs.rs (solo lectura de sus README) |
| Pesos GGUF | `qwen3-tts.cpp` con pesos 0,6B en Hugging Face (`TeALO/qwen3-tts-gguf`) | resultado de búsqueda; no probado |
| Corpus a evitar | «qwen3-tts-spanish-voices» (GPL): no se usó | indicación del dueño |
| Español de España, México y Argentina | El modelo recibe `language = spanish` sin variantes regionales; el acento lo fija la voz de referencia. Las dos voces incluidas son de México. España y Argentina: **no se diseñaron ni se verificaron** (pendiente: VoiceDesign con una descripción regional y revisión por una persona hablante) | medición propia |

### Criterios y alternativas

| Opción | Calidad | RAM (8 GB) | Velocidad | Distribución sin firma | Cadena de suministro | Veredicto |
| --- | --- | --- | --- | --- | --- | --- |
| **Qwen3-TTS 0,6B 8 bits + MLX (elegida)** | Alta según el modelo; sin oído | pico 5,1 GB (huella) con la memoria del decodificador acotada | ~1,05 s de cálculo por s de audio | Descarga bajo demanda de ~2 GB; Python aislado gestionado por la app | Todo con hash o versión fijada; solo ruedas binarias | Elegida |
| Qwen3-TTS 1,7B | Mejor en teoría | más memoria que 0,6B | más lento | igual | igual | No medida: no cabe con holgura en 8 GB junto al decodificador |
| Qwen3-TTS en Rust (Candle, `qwen_tts`) | Igual modelo | sin medir | sin medir | Un solo binario, sin Python (ideal) | Una dependencia nueva a auditar | **Alternativa a evaluar**: no se probó. Es la vía natural para quitar Python en Windows/Linux |
| PyTorch oficial (`qwen-tts`) | Igual modelo | pesado en CPU/MPS (float32 en 0,6B) | lento sin CUDA | ~3 GB de PyTorch | grande | Solo para CUDA en Windows/Linux (pendiente) |
| Pocket TTS (Kyutai) | menor | baja | rápida | ligera | pesos CC BY 4.0 | Propuesta anterior (doc 12); sin español verificado |
| `say` / eSpeak | baja («dan miedo») | nula | inmediata | nada que descargar | del sistema | **Se conserva como respaldo** con aviso de calidad baja |

## Seguridad de la cadena de suministro

- Pesos: URL, tamaño y SHA-256 fijados por archivo; descarga `https` solo desde `huggingface.co`, `hf.co`, `github.com` y `githubusercontent.com` (también las redirecciones); una descarga con hash distinto se borra y se informa; la marca `.verified` solo se escribe tras verificar todos. Los hashes de los archivos LFS coinciden con los que publica Hugging Face para esa revisión (`make_manifest.py` lo comprueba); los archivos pequeños de configuración se fijaron tras revisar la descarga.
- Código: nada se ejecuta al descargar. Las dependencias se instalan con `--require-hashes --no-deps --only-binary :all:` (sin `setup.py`, sin compilar). `uv` se descarga con su SHA-256 fijado. El sidecar se ejecuta con `python -I` (ignora variables y rutas del usuario), con entorno vacío salvo lo imprescindible y en modo sin conexión (`HF_HUB_OFFLINE=1`).
- Aislamiento: el servicio escucha solo en loopback, valida `Host`, limita el cuerpo a 64 KiB, solo acepta ids de voz de una lista de caracteres y rutas dentro del almacén de voces.
- Riesgos que quedan: (1) `uv` descarga el intérprete de Python y las ruedas desde GitHub y PyPI; las ruedas llevan hash fijado, el intérprete lo verifica `uv` con los hashes de su propio catálogo (no verificado por Ferimenty); (2) la conversión MLX la publica `mlx-community`, no Qwen: se fijó por revisión y hash, pero no se comparó numéricamente con los pesos oficiales; (3) la revisión del 2026-01-25 no recibe actualizaciones: hay que reevaluar al subir la versión.

## Arquitectura

```
front ── HTTP ──> ferimenty-adapter-http ──> CatalogService (app) ──> SpeechSynthesizer (puerto)
                                                                         │
                          QwenTts (crate ferimenty-adapter-tts-http) ────┤ respaldo: SayTts
                          ├─ installer: pesos con hash + uv + venv
                          ├─ almacén de voces propias (voces/<id>/sample.wav + meta.json)
                          └─ servicio: python -I qwen_server.py (loopback, 1 proceso)
```

- `list_voices` no arranca nada: sale del catálogo embebido, del almacén y del respaldo.
- Sin modelo descargado: `default` y las voces del sistema suenan con `say` (rotuladas «calidad básica»); una voz de Qwen responde un error claro que explica la descarga.
- `version()` es estable: `tts-qwen/1 (Qwen3-TTS-12Hz-0.6B-Base-8bit@50f45ef) + <respaldo>`.
- Texto: `normalize_for_speech` expande cifras, porcentajes, monedas, horas, siglas y abreviaturas; el sidecar parte en frases de hasta 260 caracteres, recorta silencios de los bordes, pone 0,30 s entre frases y 0,28 s al final (pausa entre beats) y nivela a −20 dBFS de RMS. La duración que alimenta los tiempos es la **medida en el WAV** (como siempre).
- Turno de recursos: `tts` comparte el turno del equipo con Ollama y Chromium; la etapa de voz y la vista previa matan el sidecar antes de soltarlo. El sidecar se retira solo tras 120 s sin uso y si cambia su proceso padre.

## Resultados medidos

Ver la sección siguiente, completada con la ejecución real (entorno y comandos incluidos).
