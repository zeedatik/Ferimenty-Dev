# Voz de calidad con Qwen3-TTS: decisión, alternativas y riesgos

Estado: implementado y medido en macOS arm64 (contrato [v14](CAMBIO-14.md)). Windows y Linux: diseñado, **sin probar**. Investigación y mediciones del 2026-11-24 y 2026-11-25. No se puede escuchar el audio desde el entorno de desarrollo: la calidad perceptiva (naturalidad, acento, parecido de la réplica) **no está verificada por oído**; solo hay métricas objetivas.

## Voces y turnos de diálogo

Ferimenty incluye dos referencias sintéticas en español mexicano para su modelo Base, Lucía (`qwen-es-f`) y Mateo (`qwen-es-m`), además de las réplicas configuradas por el usuario. La variante oficial CustomVoice de Qwen ofrece nueve voces predefinidas con idiomas nativos chino, inglés, japonés y coreano y admite síntesis en español. Base permite generar con referencias de audio. [Catálogo de Ferimenty](../../tools/tts-sidecar/voices/catalog.json) · [Qwen3-TTS](https://github.com/QwenLM/Qwen3-TTS/blob/main/README.md#python-package-usage).

Un párrafo aprobado que comienza por `[voz femenina: Inés]` o `[voz masculina: Darío]` reserva una intervención hablada. Las marcas cuentan como reparto y las palabras habladas determinan la duración. Ferimenty mantiene la voz para el mismo personaje, da preferencia a una referencia instalada de calidad compatible y envía a síntesis y subtítulos solo la intervención. Cada escena tiene una voz a la vez. La narración conserva la voz del proyecto. Si faltan voces compatibles o el tope de escenas obliga a juntar hablantes, la segmentación devuelve un aviso de validación para ajustar el guion o la cantidad de escenas. [Segmentación del diálogo](../../crates/ferimenty-app/src/dialogue.rs).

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
- `version()` identifica la política vigente de síntesis como `tts-qwen/2 (Qwen3-TTS-12Hz-0.6B-Base-8bit@50f45ef) + <respaldo>`. La voz expande `a.m.` y `p.m.` igual que las variantes con espacios. Qwen limita los tokens por frase, comprueba duración y señal e intenta de nuevo una vez si el tramo llega al tope, queda vacío o excede el límite. Dos fallos producen un error de síntesis con el que se puede reintentar la etapa. [Sidecar de síntesis](../../tools/tts-sidecar/qwen_server.py).
- Texto: `normalize_for_speech` expande cifras, porcentajes, monedas, horas, siglas y abreviaturas; el sidecar parte en frases de hasta 260 caracteres, recorta silencios de los bordes, pone 0,30 s entre frases y 0,28 s al final (pausa entre beats) y nivela a −20 dBFS de RMS. La duración que alimenta los tiempos es la **medida en el WAV** (como siempre).
- Turno de recursos: `tts` comparte el turno del equipo con Ollama y Chromium; la etapa de voz y la vista previa matan el sidecar antes de soltarlo. El sidecar se retira solo tras 120 s sin uso y si cambia su proceso padre.

## Resultados medidos


Entorno: MacBook Air M1, 8 GB, macOS 26.1 (Darwin 25.6.0), arm64; Python 3.12.16; `mlx` 0.32.4; `mlx-audio` 0.6.5; modelo `Qwen3-TTS-12Hz-0.6B-Base-8bit@50f45ef`; sin Ollama ni Chromium cargados durante la voz. Perfil `media-voz` (LLM falso, voz Qwen real, Chromium y FFmpeg reales).

### Locución de unos 30 s (texto con cifras, siglas y abreviaturas)

`bench/voz/medir.py` (sidecar arrancado como lo hace la app, `time -l` para la memoria) y `crates/ferimenty/tests/voice_real.rs` (la app completa). ffprobe: `pcm_s16le`, 24 000 Hz, 1 canal, en todos los casos.

| Caso | Audio | Cálculo | s de cálculo por s de audio | RMS | Mayor silencio interno | f0 mediana |
| --- | --- | --- | --- | --- | --- | --- |
| `qwen-es-f` (medir.py, 2 ejecuciones) | 29,7 y 31,1 s | 32,8 y 32,5 s | 1,10 y 1,04 | −21,5 dBFS | 0,55 y 0,73 s | 207 y 211 Hz |
| `qwen-es-f` (app, 1.ª llamada con arranque en frío) | 29,0 s | 68,8 s | 2,37 | −21,3 dBFS | 0,49 s | 200 Hz |
| `qwen-es-m` (app) | 29,6 s | 30,4 s | 1,03 | −21,6 dBFS | 0,69 s | 138 Hz |
| Voz replicada (app) | 32,0 s | 28,8 s | 0,90 | −21,6 dBFS | 0,78 s | 169 Hz |

Memoria del sidecar (modo x-vector con decodificador en trozos de 40 fotogramas): **pico de huella 5,1 GB, RSS máximo 1,56 GB** (`/usr/bin/time -l`). Sin esa limitación el pico era 6,3 GB (y 6,8 GB con ICL). La mayor parte es el decodificador de audio, que crece con la duración de lo que decodifica. En una Mac de 8 GB solo cabe si el resto está cerrado: por eso hay un turno único de recursos pesados y el sidecar muere al terminar. La primera llamada tras arrancar tarda más (carga del modelo, compilación de kernels de Metal y lectura de 2 GB desde disco).

Los silencios (borde inicial 0,04 s, final 0,33 s, internos menores de 0,8 s) no superan 1 s: no hay huecos largos. La f0 femenina (~200 Hz) y la masculina (~138 Hz) son coherentes con el género pedido.

### Réplica con una muestra generada con `say`

Muestra de entrada de prueba (voz `Paulina` del sistema, sin voces de terceros), subida como MP3 de 20,3 s y normalizada por FFmpeg a WAV mono 24 kHz. f0 de la muestra 169 Hz y de la salida 169 Hz.

#### Similitud de locutor

Coseno entre embeddings del codificador de locutor **del propio Qwen3-TTS** (`bench/voz/similitud_wavs.py`): salida replicada 0,988; voz incluida femenina 0,948; masculina 0,938. En una medición previa con dos muestras de `say` (`bench/voz/similitud.py`) el modo x-vector dio 0,988 y 0,981 con su muestra frente a 0,91 a 0,97 con otras voces; el modo ICL 0,991 y 0,981, con el doble de tiempo y 2 GB más de memoria. **Límites**: el espacio de embeddings está muy comprimido (voces distintas dan 0,9 o más), el x-vector está condicionado por ese mismo embedding (métrica optimista) y no hay un modelo independiente de verificación de locutor en el entorno. No sustituye escuchar.

### Descarga e instalación

- Con los pesos ya en disco, la verificación SHA-256 de 12 archivos (1,99 GB) tardó 26 s. Instalación del entorno (uv, Python 3.12 y 42 paquetes con hash): la hizo el instalador de la app en una carpeta vacía y dejó `runtime.json`. Descarga completa desde Hugging Face en una carpeta vacía: se observaron 637 MB en unos 3 min (~3,5 MB/s en la red de la prueba) sin llegar a cronometrar los 1,99 GB completos; la corrida de ese intento se interrumpió por un fallo del arnés y no se repitió desde cero. La reanudación y el rechazo de hashes erróneos sí están probados con un servidor local (`crates/ferimenty-adapter-tts-http/tests/qwen.rs`).

### E2E completo

`FERIMENTY_VOICE_HOME="$HOME/Library/Application Support/Ferimenty" scripts/e2e.sh --profile voz --seconds 45 --nodes 10` (binario `debug`): 10 escenas, MP4 H.264/AAC 1080×1920 de **59,1 s** con audio de 59,1 s y WAV fuente de 59,084 s; `python3 scripts/verify-render.py DATA --min-scenes 8`: códec y resolución, duración dentro de un fotograma, 10 escenas con PNG, cero intervalos negros y subtítulos quemados, todo verdadero (con el mínimo por omisión de 15 escenas `scene_count` da falso solo porque esta corrida pidió 10). La voz real alimentó los tiempos: la duración de cada beat es la medida en su WAV.

### Qué no está verificado

- La calidad perceptiva (naturalidad, acento mexicano, parecido de la voz replicada): nadie la escuchó. Hay que hacer la prueba auditiva A/B del doc 12 §6.
- 1,7B: no se midió. El 0,6B cumple las métricas objetivas (sin huecos, nivel estable, cálculo ~1 s por s de audio) y el 1,7B añadiría memoria sobre un pico que ya es de 5 GB.
- España y Argentina; Windows y Linux (CUDA o CPU); Intel Mac; una Mac con menos de 8 GB.
- Descarga completa desde cero cronometrada.

## Voces de inglés

El catálogo incluye Ryan y Aiden (`en-US`), los dos locutores nativos de inglés documentados por Qwen3-TTS CustomVoice. También incluye una voz femenina en inglés de Serena, locutora multilingüe cuyo idioma nativo es chino. Las tres referencias se prepararon con la conversión MLX de Qwen3-TTS-12Hz-0.6B-CustomVoice-4bit, revisión `08c72cad5e2fd0f41730c8bd1f28149585e46361`, semillas 16, 17 y 18 respectivamente y el texto indicado en el catálogo. Ferimenty embebe esos WAV y los usa con su modelo Base local. La nueva entrega conserva el mismo modelo de ejecución que ya tienen instalados quienes usan Lucía o Mateo. [Voces oficiales](https://github.com/QwenLM/Qwen3-TTS#custom-voice-generate) · [Conversión MLX](https://huggingface.co/mlx-community/Qwen3-TTS-12Hz-0.6B-CustomVoice-4bit).

El idioma del proyecto viaja al sintetizador y al alineador. La expansión española de cifras y siglas se aplica solo a pistas en español. En inglés, la muestra de escucha usa una frase inglesa. Sin el modelo de voz instalado, el catálogo básico en macOS puede ofrecer Samantha o Daniel si están disponibles.
