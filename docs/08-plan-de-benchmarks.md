# 08 - Plan de benchmarks (Mac y Linux/VPS)

> **Estado a 2026-11-25.** Plan sin ejecutar en un VPS. En la Mac M1 de 8 GB existen mediciones parciales, no las de este plan: [15](15-verificacion-medios.md), [16](16-evaluacion-twil-local.md), las rondas de `bench/twil/`, `bench/fidelidad/` (escenas) y `bench/voz/` (voz Qwen3-TTS, [VOZ-QWEN-TTS](contratos/VOZ-QWEN-TTS.md#resultados-medidos)). Los Mermaid se renderizaron sin errores el 2026-11-25.

Objetivo: reemplazar las estimaciones [E] de `03-vps-modelos-y-capacidad.md` por mediciones propias y decidir **qué nivel de un solo VPS** (y, si hace falta, qué proveedor) sostiene el producto. Toda la producción corre en un solo VPS; la Mac del dueño solo sirve para desarrollar y ejecutar estos bancos. Todo es reproducible y portable: mismo código y mismos prompts en macOS (Apple Silicon), Linux x86_64 y Linux ARM64. Este documento solo define el plan; **las carpetas y scripts de la sección 9 aún no se crean**.

## 1. Principios de reproducibilidad

- Una sola herramienta: crate Rust `ferimenty-bench` (CLI) más scripts `sh` finos. Sin dependencias de Python en el camino crítico; Python solo opcional para la similitud de voz (sección 5.4).
- Todo LLM se mide contra una API compatible con OpenAI de `llama-server` (llama.cpp), el mismo adaptador que usará producción, **por TLS/mTLS** como en producción (sidecar TLS delante de `llama-server`, doc 04 §1.2), porque el coste del cifrado forma parte de la medición; `llama-bench` es un microbanco de la librería y no cuenta como enlace. En la Mac de desarrollo (solo desarrollo y pruebas) se ejecuta nativo con Metal (`-ngl 99`); en el VPS (Linux) con CPU (`-ngl 0`). Docker en macOS no ve Metal, así que en la Mac el LLM se mide nativo y el resto puede ir en Docker.
- Fijar y registrar: versión de llama.cpp (commit), hash SHA-256 de cada GGUF, versión de Chromium (Playwright o chromiumoxide fijada), versión de ffmpeg, versión del modelo TTS, cuantización, `--threads`, `--parallel`, `--ctx-size`, semillas.
- Cada ejecución escribe un `env.json` con CPU/núcleos, RAM, ancho de banda (opcional, `stream` o `sysbench`), SO, kernel, gobernador de energía, temperatura inicial, y un `run_id`.
- Condiciones: máquina sin otra carga, sin batería (Mac enchufado, `caffeinate -i`), 1 calentamiento descartado + **5 repeticiones** (reportar mediana, p95 y desviación). Modelo "frío" (primer arranque) y "caliente" se reportan por separado.
- Temperatura 0.2, semilla fija para métricas de velocidad; temperatura 0.7 con 3 semillas para calidad.
- Los modelos de licencia no comercial (TwIL-8B) solo se miden en la máquina del dueño y sus resultados no se publican. TwIL-8B ya tiene una medición local en la Mac de 8 GB ([16](16-evaluacion-twil-local.md)); se descarta por ahora, por lo que las filas de TwIL de las tablas 6.1 y 6.2 no se rellenarán salvo que se reevalúe en hardware más holgado.

## 2. Modelos y datos de entrada

| Rol | Modelo | Perfil |
|---|---|---|
| Guion rápido | Qwen3-4B-Instruct-2507 Q4_K_M | `script-fast` |
| Guion con razonamiento | Qwen3-4B-Thinking-2507 Q4_K_M, tope de razonamiento 1k tokens | `script-think` |
| Código, no comercial | TwIL-8B Q4_K_M balanced (`enable_thinking=False` y, aparte, thinking acotado) | `code-nc` |
| Código, comercial | Qwen3-8B Q4_K_M y Seed-Coder-8B-Instruct Q4_K_M (se mide cada uno) | `code-commercial` |
| TTS | Pocket TTS (y, como control opcional, Kokoro+OpenVoice) | `tts` |

Corpus (en `bench/corpus/`, versionado):
- 30 **ideas de historia** en español (10 cortas, 10 medias, 10 largas) para el guion.
- 30 **momentos clave** (descripción de escena + estilo + personajes) para el LLM de código, cubriendo los 5 presets (stickman, realista, anime, animación, abstracto) y 2 formatos (1080x1920 y 1920x1080).
- 3 voces de referencia en español (hombre, mujer, voz con acento marcado), cada una de 30 s limpios con licencia de uso confirmada, más 20 frases de prueba (10-40 palabras) y 3 párrafos de ~1 minuto.
- **Esquema de escena** `scene.schema.json` (definido por el equipo en la fase 2): campos obligatorios (`viewport`, `background`, `elements[]` con tipo, texto y posición, `palette`), límites de tamaño, y reglas de seguridad (sin `<script>`, sin URL externas, sin `@import`, solo SVG/CSS inline).

## 3. Métricas

### 3.1 LLM de guion y de código (rendimiento)

| Métrica | Definición | Cómo se obtiene |
|---|---|---|
| Prefill tok/s | Tokens de prompt procesados por segundo | `llama-bench -p 512,2048` |
| Decode tok/s | Tokens generados por segundo en un flujo | `llama-bench -n 128,512`; y por streaming real |
| TTFT | Tiempo hasta el primer token con prompt de 2k tokens (sistema de 1.8k + tarea de 200) | Cliente `ferimenty-bench` en streaming |
| TTFT con caché de prefijo | Igual, con `cache_prompt` activo | idem |
| Decode agregado | tok/s totales con `--parallel` = 1, 2, 3 | N clientes simultáneos |
| Tokens por escena | Tokens de salida por momento clave | Contador del servidor |
| Tokens de razonamiento | Para thinking/TwIL: tokens dentro de `<think>` | Conteo del stream |
| Carga del modelo | Segundos hasta `/health` listo, fría y caliente | |

Para guion: además longitud (palabras/segundo objetivo, ~2.0 palabras/s), conformidad con el JSON Schema del guion (%) y presupuesto de razonamiento respetado (%).

### 3.2 Calidad de código de escena

Sobre los 30 momentos x 3 semillas x cada modelo de código x cada formato; con hasta 2 reintentos que reciben el error como feedback.

| Métrica | Definición |
|---|---|
| `valid_html@0` | % de salidas que pasan el validador (HTML parseable, esquema de escena, reglas de seguridad) sin reintento |
| `valid_html@2` | % válidas tras ≤2 reintentos |
| Reintentos medios | Reintentos por escena |
| Éxito de screenshot | % de escenas con PNG correcto (sin timeout, sin página en blanco: >2 % de píxeles distintos al fondo) |
| Legibilidad automática | Texto dentro del viewport (todas las cajas de texto contenidas), cuerpo ≥ 28 px en 1080p, contraste WCAG ≥ 4.5:1, sin solapamiento de cajas de texto > 10 % del área |
| Calidad visual humana | 2 revisores a ciegas, escala 1-5 (composición, estilo pedido, fidelidad al texto de la escena), 90 imágenes por modelo |
| Fidelidad al preset | Revisor: ¿se reconoce el preset pedido? (sí/no) |
| Coste en tokens | Mediana de tokens por escena válida (incluye reintentos) |

La fracción de escenas que acaban en "escena de respaldo por plantilla" también se reporta.

### 3.3 TTS y voz clonada

| Métrica | Definición |
|---|---|
| Tiempo por minuto de audio | Segundos de síntesis por 60 s de audio generado (3 párrafos de ~1 min, mediana) |
| RTF | `tiempo_síntesis / duración_audio` (menor es mejor; RTF < 0.5 = al menos 2x tiempo real) |
| Latencia al primer audio | Segundos hasta el primer fragmento (si hay streaming) |
| Coste del embedding de voz | Segundos para procesar la muestra de 30 s (una vez por usuario) |
| Inteligibilidad (WER) | Transcribir el audio con `whisper-rs` modelo `base`/`small` y comparar con el texto; WER normalizado |
| Similitud de voz | Coseno entre embeddings de locutor (ECAPA-TDNN o WeSpeaker/ONNX) de la muestra de referencia y el audio generado; línea base = coseno entre dos fragmentos reales distintos de la misma voz, y entre voces distintas |
| Preferencia humana | A/B a ciegas de 3 oyentes: ¿suena como la muestra? (1-5) y naturalidad (1-5), voz clonada vs voz predefinida |
| RAM pico | Ver 3.5 |

### 3.4 Screenshot y ensamblado

| Métrica | Definición |
|---|---|
| Screenshot por escena | ms, navegador frío (lanzar Chromium) y reutilizado (nueva pestaña), 1080x1920 y 1920x1080; mediana y p95 |
| Screenshot en lote | 10 escenas en 1 Chromium, y 2 Chromium en paralelo |
| Ensamblado ffmpeg | Segundos para 10 PNG + audio 60 s + subtítulos ASS quemados, `libx264 -preset veryfast -tune stillimage -pix_fmt yuv420p`, sobre 1080x1920/30 fps, y repetido con 180 s |
| Salida | Tamaño del MP4 y comprobación con `ffprobe` (duración ± 0.1 s) |
| Opcional Mac | `h264_videotoolbox` solo como dato informativo; la línea base portable es `libx264` |

### 3.5 Recursos y concurrencia

- **RAM pico** por proceso y total, con muestreo cada 1 s del grupo de procesos (`ps`/`/usr/bin/time -l` en macOS, `/usr/bin/time -v` y cgroups en Linux, `docker stats`), más presión de memoria/swap (`vm_stat` en Mac, `free`/`vmstat` en Linux) y CPU media.
- **Concurrencia de trabajos de extremo a extremo**: 1, 2, 3 y 5 jobs simultáneos de video de 60 s (10 escenas) lanzados a la vez contra el planificador real o un simulador mínimo con la misma cola y prioridades. Por cada nivel:
  - tiempo total por job (mediana, p95), tiempo de cada etapa;
  - throughput en videos/hora sostenido;
  - RAM pico, swap, picos de CPU, temperatura y estrangulamiento (en Mac: `powermetrics`, requiere sudo);
  - errores y reintentos; jobs abandonados.
- En `e2e` las **pistas de voz y de escenas se lanzan en paralelo** y el ensamblado espera a ambas (doc 04 §3.2); se reporta el tiempo de cada pista y el del ensamblado por separado.
- **Prioridades de la cola** (tabla única de doc 03 §7.1): con una cola cargada de trabajos P4 ("regenerar todo") y P2, medir la **espera en cola de una regeneración manual de escena (P1)** y de un guion rápido (P0); deben ser una fracción de la de un trabajo P2/P4.
- **Prueba de 30 min** con 10 jobs encolados (llegada simultánea) para validar la espera de la cola (sección 4.5 del doc 03) y el trato justo entre usuarios.

## 4. Procedimiento por máquina

1. `bench env` captura `env.json`.
2. `bench llm` ejecuta los 5 modelos: `llama-bench` y luego el cliente de streaming a `--parallel` 1, 2, 3.
3. `bench code` genera las escenas (con validación y reintentos), toma los screenshots y calcula la legibilidad.
4. `bench tts` con las 3 voces: RTF, WER, similitud de locutor; exporta los WAV para la escucha A/B.
5. `bench shot` y `bench ffmpeg` aislados.
6. `bench e2e --jobs 1,2,3,5` ejecuta el pipeline completo con el corpus.
7. `bench report` consolida CSV/JSON en un resumen Markdown y la tabla de la sección 6.

Máquinas candidatas: (1) la Mac de desarrollo (solo referencia de desarrollo, no es una opción de producción); (2) VPS Hetzner CAX31 (ARM) y CAX41/CX53 (x86), alquilados por horas; (3) opcional un VPS de Contabo/Netcup. Ejecutar los mismos comandos con el mismo commit de código.

## 5. Notas de implementación de los bancos

### 5.1 LLM
Usar `llama-bench -m <gguf> -p 512,2048 -n 128,512 -t <hilos> -ngl <0|99> -r 5 -o json`. En Linux probar `-t` = núcleos físicos y = hilos; en Mac, el `-t` por defecto. El cliente de streaming mide TTFT con `stream:true` y cuenta tokens por `usage`/chunks.

### 5.2 Calidad de código
Un mismo prompt de sistema (plantilla del playbook de escenas) y esquema de escena, con gramática JSON de llama.cpp cuando el modelo la soporte. El validador es una librería Rust compartida con el backend (para que el benchmark mida lo que se usará): `html5ever` para parseo, reglas de seguridad por listas blancas, `schemars`/`jsonschema` para el esquema. El screenshot usa Chromium con versión fijada y viewport exacto; la legibilidad automática se calcula ejecutando un pequeño script del lado del arnés (no del HTML generado) que mide `getBoundingClientRect()` y estilos computados.

### 5.3 TTS
Reportar todos los tiempos en el mismo hilo/hilos de CPU que usará producción (2-4). El "tiempo por minuto de audio" se calcula con párrafos de ~150 palabras en español.

### 5.4 Similitud de voz
Embeddings con un modelo de locutor ONNX ejecutado desde el propio `ferimenty-bench` (`ort`); alternativa de laboratorio con SpeechBrain (Python, `python -I`, en un entorno aislado). Los umbrales de coseno dependen del modelo de embedding: **calibrar** con la línea base de la misma voz real frente a otra voz distinta antes de fijar el criterio de aprobación.

## 6. Tabla de resultados (vacía; una copia por máquina)

Máquina: ______  CPU/RAM: ______  Fecha: ______  Commit: ______

### 6.1 LLM

| Modelo | Prefill tok/s | Decode tok/s (1 flujo) | Decode agregado (x2 / x3) | TTFT 2k (frío / caché) | RAM pico | Carga (s) |
|---|---|---|---|---|---|---|
| Qwen3-4B-Instruct | | | | | | |
| Qwen3-4B-Thinking (tope 1k) | | | | | | |
| TwIL-8B (solo dueño) | ver [16](16-evaluacion-twil-local.md); no repetido en este formato | | | | | |
| Qwen3-8B | | | | | | |
| Seed-Coder-8B | | | | | | |

### 6.2 Calidad de código de escena (por modelo y formato)

| Modelo | `valid_html@0` | `valid_html@2` | Reintentos medios | Éxito screenshot | Legibilidad auto | Calidad humana (1-5) | Tokens/escena | % respaldo |
|---|---|---|---|---|---|---|---|---|
| Qwen3-4B-Instruct | | | | | | | | |
| TwIL-8B (solo dueño) | ver [16](16-evaluacion-twil-local.md); no repetido en este formato | | | | | | | |
| Qwen3-8B | | | | | | | | |
| Seed-Coder-8B | | | | | | | | |

### 6.3 TTS y resto del pipeline

| Medida | Resultado |
|---|---|
| TTS: s por minuto de audio / RTF | |
| TTS: embedding de 30 s (s) | |
| WER | |
| Similitud de voz (coseno; línea base misma voz / otra voz) | |
| Naturalidad / parecido humano (1-5) | |
| Screenshot por escena (frío / reutilizado, 1080x1920 / 1920x1080) | |
| ffmpeg 60 s / 180 s (s) | |
| RAM pico del Chromium | |

### 6.4 Concurrencia de extremo a extremo (video de 60 s)

| Jobs | Tiempo medio | p95 | Videos/hora | RAM pico | Swap | Errores | Notas |
|---|---|---|---|---|---|---|---|
| 1 | | | | | | | |
| 2 | | | | | | | |
| 3 | | | | | | | |
| 5 | | | | | | | |

## 7. Criterios de aprobación

Los umbrales son objetivos iniciales [E] y se ajustan tras la primera ronda; lo importante es fijarlos antes de mirar los resultados.

| Criterio | Aprobado | Mínimo aceptable | Rechazado |
|---|---|---|---|
| `valid_html@2` del modelo de código | ≥ 95 % | ≥ 85 % | < 85 % |
| Éxito de screenshot | ≥ 99 % | ≥ 97 % | < 97 % |
| Legibilidad automática | ≥ 90 % de escenas | ≥ 80 % | < 80 % |
| Calidad visual humana media | ≥ 3.8 / 5 | ≥ 3.2 / 5 | < 3.2 |
| Decode tok/s del 4B (1 flujo) | ≥ 15 | ≥ 8 | < 8 |
| Tiempo de un video de 60 s en solitario | ≤ 12 min | ≤ 25 min | > 25 min |
| Video de 60 s con 3 jobs simultáneos, p95 | ≤ 30 min | ≤ 50 min | > 50 min |
| Videos/hora sostenidos (5 jobs) | ≥ 8 | ≥ 4 | < 4 |
| TTS: RTF | ≤ 0.4 | ≤ 0.8 | > 0.8 |
| WER del TTS | ≤ 5 % | ≤ 10 % | > 10 % |
| Similitud de voz | ≥ línea base misma voz − 10 % | ≥ punto medio entre misma voz y otra voz | por debajo |
| Preferencia humana de parecido | ≥ 3.5 / 5 | ≥ 3 / 5 | < 3 |
| Screenshot por escena (reutilizado) | ≤ 1.5 s | ≤ 3 s | > 3 s |
| ffmpeg 60 s | ≤ 45 s | ≤ 90 s | > 90 s |
| RAM pico total | ≤ 75 % de la RAM | ≤ 90 % | > 90 % o swap sostenido |
| Errores en 5 jobs | 0 | ≤ 1 recuperable | > 1 o pérdida de job |
| Espera en cola de una regeneración manual (P1) con cola cargada de P2/P4 | ≤ 2 min | ≤ 5 min | > 5 min |
| Sobrecoste del TLS/mTLS (decode por el cliente a través del sidecar frente al `llama-bench` sin red, que es un microbanco y no un enlace) | ≤ 3 % | ≤ 8 % | > 8 % |

### 7.1 Regla de decisión sobre el VPS único

La producción es **un solo VPS** (doc 03 §8). Estas reglas eligen su nivel; no hay otra rama de despliegue ni equipos propios.

- **Nivel mínimo aceptable**: el menor nivel (CAX31/CAX41/CX53, etc.) que cumple al menos "mínimo aceptable" en decode 4B, tiempo de video en solitario, p95 con 3 jobs y videos/hora >= 4, a un precio <= ~45 EUR/mes. La expectativa [E] es que solo un nivel XL cumpla con holgura y que 10 usuarios simultáneos saturen la cola: se compensa con cola justa, ETA honesta y cuotas (doc 03 §7).
- **Escalar el VPS** (nivel superior o proveedor con más ancho de banda de memoria) si la espera del 10.º usuario en la prueba de 10 jobs supera 90 min [E] o el p95 con 3 jobs supera "mínimo aceptable".
- **Prioridades**: se aprueban si, con la cola cargada, la espera en cola de P1 (regeneración manual) y P0 (guion rápido) es una fracción pequeña de la de P2/P4 (criterio en la tabla de la sección 7).
- **Subir a modelo 8B comercial** en producción solo si mejora la calidad humana media >= 0.4 puntos y su tiempo de video sigue <= "mínimo aceptable"; si no, 4B con plantillas.
- **Más capacidad que un VPS**: si ningún VPS cumple "mínimo aceptable" en tiempo con 3 jobs, queda como decisión futura mover workers a otro host reutilizando el contrato pull con leases y mTLS (doc 03 §8.2); no se decide en este plan.
- Cualquier configuración rechazada por seguridad (HTML ejecutándose sin aislamiento, o algún enlace sin TLS/mTLS) queda descartada aunque rinda.

## 8. Entregables de la primera ronda

1. `results/<fecha>/<máquina>/` con `env.json`, CSV por banco y WAV/PNG de muestra.
2. Resumen en Markdown con las tablas rellenas y la decisión según 7.1.
3. Actualización de `03-vps-modelos-y-capacidad.md`: cada [E] sustituido por un [V] propio, con el `run_id`.
4. Lista de fallos observados de HTML (para mejorar el prompt, el esquema y las plantillas).

## 9. Estructura de carpeta y scripts a crear después (no se crean todavía)

```
bench/
  README.md                  # cómo ejecutar en Mac y en Linux
  Cargo.toml                 # crate ferimenty-bench (miembro del workspace)
  src/
    main.rs                  # subcomandos: env, llm, code, tts, shot, ffmpeg, e2e, report
    llm.rs                   # cliente OpenAI-compatible, TTFT, tok/s, --parallel
    code_quality.rs          # validador, screenshot, legibilidad
    tts.rs                   # RTF, WER, similitud de locutor
    ffmpeg.rs
    e2e.rs                   # lanzamiento de N jobs y muestreo
    sampler.rs               # RAM/CPU/swap cada 1 s (cross-platform)
    report.rs                # CSV/JSON -> Markdown
  scripts/
    00_env.sh                # captura entorno y versiones
    05_pki_dev.sh            # raíz de desarrollo y certificados para los bancos (como `make pki-dev`)
    10_fetch_models.sh       # descarga GGUF y pesos TTS con verificación de hash
    20_start_llm.sh          # llama-server + sidecar TLS (Metal nativo en la Mac de desarrollo, CPU en el VPS)
    30_bench_llama.sh        # llama-bench con las matrices de la sección 5.1
    90_run_all.sh            # orquesta una ronda completa
  docker/
    compose.render.yml       # Chromium (versión fijada) + ffmpeg, sin red de salida (sin red no hay TLS que aplicar)
    compose.tts.yml          # Pocket TTS
    Dockerfile.render
    Dockerfile.tts
  corpus/
    stories.es.jsonl         # 30 ideas
    scenes.es.jsonl          # 30 momentos clave
    voices/                  # 3 muestras de 30 s + consentimiento
    sentences.es.txt
    scene.schema.json
  models.lock                # nombre, URL, SHA-256 de cada modelo
  results/                   # ignorado por git salvo resúmenes
    <fecha>/<máquina>/...
  RESULTS_TEMPLATE.md        # tablas de la sección 6
```

Orden sugerido de construcción: `env` y `llm` (medio día), `code` con validador (1-2 días, comparte código con el backend), `tts` (medio día), `shot` y `ffmpeg` (2 horas), `e2e` (1 día). La primera ronda completa en la Mac de desarrollo y luego en 2 VPS por horas.
