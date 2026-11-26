# Ferimenty en Docker para Linux

> **Estado a 2026-11-25.** `docker compose -f deploy/docker/compose.yaml config --quiet` pasa (Docker 29.9.3, macOS arm64). La imagen y los resultados de este documento son del 2026-11-23, con el contrato vigente entonces; **no se reconstruyó con el contrato v14**, así que la voz Qwen3-TTS (solo macOS arm64), el motor animado y la biblioteca de símbolos no están verificados en Linux ni en Docker. El perfil Docker sigue con eSpeak NG (`adapter = "http"`). No hay VPS real ni amd64 probados. Pendientes completos en la última sección y en el [registro de continuidad](continuidad.md#estado-actual-2026-11-25).

El paquete ofrece el front y los casos de uso Rust, Ollama con Qwen3-4B instruct por CPU, síntesis de voz Linux con eSpeak NG, Chromium y FFmpeg con libass. Usa los adaptadores y la persistencia SQLite/FS del núcleo. Las imágenes se construyen desde el repositorio y el modelo se descarga al volumen de Ollama la primera vez.

## Arranque privado

Requiere Docker Engine y Compose. Ejecuta estos comandos desde la raíz del repositorio.

```sh
docker compose -f deploy/docker/compose.yaml config --quiet
docker compose -f deploy/docker/compose.yaml up -d --build --wait
curl -fsS http://127.0.0.1:8787/api/salud
docker compose -f deploy/docker/compose.yaml logs models
```

Abre `http://127.0.0.1:8787`. En un VPS se puede acceder primero por túnel SSH.

```sh
ssh -L 8787:127.0.0.1:8787 USUARIO@VPS
```

| Servicio | Interfaces y estado |
|---|---|
| `app` | Ferimenty en `0.0.0.0:8787` dentro del contenedor. Compose publica en `127.0.0.1:8787` del host. Guarda SQLite, PNG, WAV y MP4 en el volumen `projects`. |
| `ollama` | `ollama:11434` en red Compose, sin publicación en el host. Guarda pesos en el volumen `models`. Usa CPU, un modelo residente y una petición simultánea. |
| `models` | Descarga inicial de `qwen3:4b-instruct-2507-q4_K_M` y sale. La aplicación arranca cuando la descarga y el servicio de voz están listos. |
| `tts` | `tts:8765` en red privada, sin publicación en el host. Sirve una voz sintética española eSpeak NG. |

`docker compose down` conserva los volúmenes. Para respaldar el proyecto conserva el volumen de datos completo de forma coherente con SQLite. La versión rápida de Qwen ocupa aproximadamente 2.5 GB en disco antes de incluir imágenes, caché de construcción y proyectos de usuario.

### Modo razonado opcional

El arranque estándar descarga instruct. Si seleccionas el modo razonado sin configurar su modelo, el núcleo devuelve el error de perfil sin modelo de razonamiento y presupuesto positivo. Para habilitarlo, descarga el modelo en el servicio Ollama y crea un perfil local a partir de `deploy/profiles/docker.toml`.

```sh
docker compose -f deploy/docker/compose.yaml exec ollama \
  ollama pull qwen3:4b-thinking-2507-q4_K_M
cp deploy/profiles/docker.toml docker-thinking.local.toml
```

Dentro de `[llm]` en `docker-thinking.local.toml`, agrega:

```toml
thinking_model = "qwen3:4b-thinking-2507-q4_K_M"
thinking_budget_tokens = 2048
```

```sh
FERIMENTY_PROFILE="$PWD/docker-thinking.local.toml" \
  docker compose -f deploy/docker/compose.yaml up -d --force-recreate --no-deps app
```

El modelo adicional ocupa aproximadamente 2.5 GB más en el volumen. Compose limita Ollama a un modelo residente, y la memoria de inferencia varía según el contexto. Verifica el presupuesto de RAM con el contexto y la concurrencia del VPS. Un perfil que nombra un modelo sin descargarlo recibe el error de modelo no disponible de Ollama.

El perfil nativo sigue escuchando en loopback. `deploy/profiles/docker.toml` habilita de forma explícita la interfaz de contenedor con `server.container_network`. MCP HTTP sigue limitado a loopback. El navegador del perfil Docker usa `--no-sandbox` dentro de un contenedor sin privilegios, con raíz de sólo lectura, capacidades eliminadas y red privada. Antes de servir a terceros, define la frontera de acceso con un proxy TLS y autenticación de aplicación, y valida el aislamiento del navegador para esa exposición. Los planes web y de seguridad describen los requisitos de cuentas, autorización y TLS interno. [Arquitectura web](04-arquitectura.md) · [Plan de seguridad](06-plan-de-seguridad.md)

## Comprobaciones

La prueba corta usa guion sintético y prueba voz, Chromium, FFmpeg y almacenamiento Linux sin descargar Qwen.

```sh
docker compose -f deploy/docker/compose.yaml build app tts
docker compose -f deploy/docker/compose.yaml up -d --wait tts
docker compose -f deploy/docker/compose.yaml run --rm --no-deps app \
  run --profile docker-smoke.toml --prompt 'Una historia corta sobre hábitos' \
  --seconds 30 --nodes 8 --force-approve
```

Tras completar el arranque privado, comprueba también los adaptadores y la generación real.

```sh
docker compose -f deploy/docker/compose.yaml exec ollama ollama list
docker compose -f deploy/docker/compose.yaml exec app ffmpeg -hide_banner -filters | grep subtitles
docker compose -f deploy/docker/compose.yaml run --rm app \
  run --profile docker.toml --prompt 'Una historia corta sobre hábitos' \
  --seconds 30 --nodes 8 --force-approve
```

El comando imprime la ruta del MP4 dentro del volumen. Se puede inspeccionar dentro del contenedor de la aplicación con `ffprobe` o descargar por la interfaz web.

## CPU, RAM y alcance verificado

Compose aplica límites predeterminados de 3 CPU y 5 GiB para Ollama y 2 GiB para la aplicación. Ajusta `FERIMENTY_OLLAMA_CPUS`, `FERIMENTY_OLLAMA_MEMORY`, `FERIMENTY_APP_MEMORY` y `FERIMENTY_PORT` en el entorno. Las cifras del motor Metal en la Mac no predicen la latencia de CPU del VPS. En la prueba de carga del VPS mide uso de cada contenedor, memoria total, duración por etapa y latencia de inferencia. [Recursos de Compose](https://docs.docker.com/reference/compose-file/deploy/) · [Memoria medida en Mac](15-verificacion-medios.md)

La etapa de escenas conserva una sola plaza de recurso pesado para Ollama y Chromium. El perfil mantiene el modelo caliente entre peticiones de una misma fase. El ejecutor descarga el modelo antes de capturar escenas. El servicio voz actual cubre narración española y no incluye embeddings, voces clonadas ni un motor neuronal.

Los manifiestos consultados incluyen Linux `arm64` y `amd64`. Las capas comprimidas de `rust:1.99.1-slim-bookworm` ocupan aproximadamente 0.26 GiB y 0.30 GiB respectivamente. `ollama/ollama:0.40.16` ocupa 2.68 GiB y 3.16 GiB respectivamente, además del modelo y la extracción de capas. En esta Mac se reservó el espacio para construir la aplicación y probar los medios. El arranque del servicio Ollama CPU y la descarga del modelo Docker quedan por verificar en un equipo con más disco.

La configuración se validó con `docker compose config`. El contrato del sidecar pasó catálogo, WAV PCM mono y rechazo de voz desconocida con una fixture local. En Docker Desktop Linux/arm64, eSpeak NG sirvió un WAV PCM mono de 22 050 Hz y 3.081 s. El build release de la app con `--build-arg CARGO_BUILD_JOBS=1` completó y exportó el manifiesto `sha256:b30302a8a716fccb7fa3ae4789c7f9677c03b8909c89e6789f06a9cf69b1df20`. La capa de runtime comprobó el filtro `subtitles`. El daemon quedó apagado en la pausa de la sesión. Queda pendiente ejecutar el smoke de captura/ensamblado, HTTP y persistencia sobre la imagen y el arranque CPU con Ollama. Consulta también las medidas de [N9/N10 en macOS](15-verificacion-medios.md).

## Integración sobre `main` y verificación en Mac (2026-11-23)

- **Decisión.** Se reaplicaron los cinco commits de `slice/docker` sobre `main` (rama `integrate/docker`, cherry-pick). Los únicos conflictos fueron de texto en `docs/continuidad.md` y `README.md`. Se corrigió un defecto de Compose: la red `private` es `internal`, y Docker no publica puertos de servicios que sólo están en redes internas, así que `127.0.0.1:8787` del host no respondía. `app` se une además a una red `edge` normal. Consecuencia: `app` puede salir a Internet. Los servicios `ollama` (salvo `downloads`) y `tts` siguen sólo en la red privada.
- **Resultado.** macOS arm64, Docker Engine 29.9.3 (Docker Desktop, aarch64), Compose 5.7.0, Rust 1.99.1. El build de `app` y `tts` con `CARGO_BUILD_JOBS=2` tardó 9 min 50 s con caché fría y completó. Voz y medios: `run --profile docker-smoke.toml ... --nodes 8` generó un MP4 H.264/AAC de 1080x1920 y 42.9 s (6.5 MB) con eSpeak NG, Chromium 156 y FFmpeg en Linux, en 4 min 16 s. Web con perfil `docker-smoke.toml` (LLM fake): `/api/salud` devolvió `status: ok` con Chromium y FFmpeg, `/` devolvió 200 `text/html`, `/api/proyectos` listó el proyecto persistido por el contenedor anterior (mismo volumen) y `/media/.../video_v1.mp4` devolvió 200 con 6 488 437 bytes. Con `cargo fmt --all -- --check` y `cargo test -j2 -p ferimenty-testkit --test arch` (5 pruebas) en verde. Se limpiaron contenedores, redes, volumen, imágenes y caché de construcción.
- **Reproducir.**

```sh
export COMPOSE_PROJECT_NAME=ferimenty-int
docker compose -f deploy/docker/compose.yaml build --build-arg CARGO_BUILD_JOBS=2 app tts
docker compose -f deploy/docker/compose.yaml up -d --wait tts
docker compose -f deploy/docker/compose.yaml run --rm --no-deps app run --profile docker-smoke.toml --prompt 'Una historia corta sobre hábitos' --seconds 30 --nodes 8 --force-approve
FERIMENTY_PORT=8799 docker compose -f deploy/docker/compose.yaml run -d --no-deps --service-ports --name fi-web app serve --profile docker-smoke.toml
curl -fsS http://127.0.0.1:8799/api/salud
docker rm -f fi-web; docker compose -f deploy/docker/compose.yaml down -v --rmi local; docker builder prune -af
```

- **Pendientes.** No se probó Ollama CPU ni la descarga de Qwen (`up --wait` completo, perfil `docker.toml`), ni amd64, ni un VPS real. Falta decidir si se restringe la salida de `app` (por ejemplo con reglas del anfitrión) ahora que usa `edge`. Los crates Cloud añadidos a `main` se compilan en la imagen aunque `ferimenty` no los use. Medir el tamaño de imagen y el tiempo con caché tibia.

## Ollama CPU en Docker en Mac: medición parcial y decisión (2026-11-23)

- **Decisión.** El LLM no va en Docker para la app local. En Mac se usa Ollama nativo con Metal y en Windows Ollama nativo. Docker queda para la web y el VPS, donde el dimensionado de CPU sigue pendiente. Se descartó la prueba B (Docker con el Ollama del host por `host.docker.internal`) por decisión del dueño, y se retiraron el perfil y el override que se habían preparado para ella.
- **Requisito de memoria de Docker Desktop.** Con el valor por omisión de esta Mac (3.8 GiB de 8) el contenedor Ollama murió por OOM (`OOMKilled=true`) con límites de 3g y 3500m, al procesar un prompt de unos 1 000 tokens con `num_ctx = 8192`. Qwen3-4B Q4_K_M con ese contexto necesita unos 3.3 GiB solo en Ollama y el pico medido fue 4.61 GiB. Para Compose completo se requieren al menos 6 GiB y 6 CPU asignados a la máquina virtual de Docker Desktop (`MemoryMiB` en su `settings-store.json`). La corrida válida usó 8 CPU y 6.77 GiB, con `FERIMENTY_OLLAMA_MEMORY=5500m`, `FERIMENTY_OLLAMA_CPUS=8` y `FERIMENTY_APP_MEMORY=1g`. Leccion: los límites de `mem_limit` por encima de la memoria de la máquina virtual no protegen, y con 8 GiB físicos la Mac no puede dar la RAM de Docker y mantener el Ollama del host a la vez.
- **Corrida parcial (intento 6).** macOS arm64, Docker Engine 29.9.x, Ollama 0.40.16 en contenedor (CPU), `qwen3:4b-instruct-2507-q4_K_M`, perfil `docker.toml`, `--seconds 30 --nodes 8 --force-approve`. Se detuvo por decisión del dueño durante Scenes, sin MP4, por lo que no hay verificación ffprobe ni `verify-render.py`.

| Etapa | Duración |
|---|---|
| Script (guion, dos rondas y memoria) | 22:59:33 a 23:07:00, 7 min 27 s |
| Segment | 23:07:00 a 23:12:32, 5 min 32 s |
| Voice (eSpeak) | menos de 1 s |
| Scenes | iniciada 23:12:32, sin terminar a los 16 min |

  Pico de Ollama: 4.61 GiB de 5.37 GiB y 1 030 % de CPU (de 800 % posibles por contenedor, margen de muestreo). La app llegó a 211 MiB en Scenes. Avisos del guion: 123 y luego 114 palabras frente a 69-93, sin protagonista con nombre, puntuación 9.0 con umbral 7 y máximo de rondas, extracción de memoria fallida («habitación» y «casa» no aparecen en el guion), voz de 38 s frente a 30 s (+26 %) y dirección degradada de la escena b05 (`title_unknown_word`). Es decir, el modelo instruct 4B en CPU produce guiones largos que el validador acepta con avisos y la generación completa tarda más de media hora.
- **Intentos previos, conservados como evidencia.** Intento 1 (3g): OOM. Intento 2: cortado por el límite de tiempo de mi comando (corría el guion). Intento 3 (3500m): OOM. Intento 4 (3700m): guion terminado, detenido para subir la memoria. Intento 5 (4400m, 6 CPU): error de transporte en Scenes que coincidió con el reinicio de Docker Desktop; no cuenta como fallo del stack (`OOMKilled=false`).
- **Dónde viven los datos.** Volumen Docker `ferimenty-pruebas_models` (pesos de Qwen, 2.5 GB, conservado para repetir) y `ferimenty-pruebas_projects` (SQLite y proyectos de las corridas, conservado). El Ollama del host guarda sus modelos en `~/.ollama` (4.9 GB: Qwen instruct, Qwen thinking y nomic-embed-text) y no se usó en estas corridas. Logs y estadísticas por intento en `/Users/luis/Documents/Ferimenty-pruebas/docker-A-ollama-contenedor/`.
- **Reproducir.** `FERIMENTY_OLLAMA_MEMORY=5500m FERIMENTY_OLLAMA_CPUS=8 FERIMENTY_APP_MEMORY=1g docker compose -f deploy/docker/compose.yaml up -d --wait ollama tts`, `docker compose -f deploy/docker/compose.yaml run --rm app run --profile docker.toml --prompt 'Una historia corta sobre hábitos' --seconds 30 --nodes 8 --force-approve`. Ejecutar en segundo plano: dura más de 30 min.
- **Pendientes.** Terminar Scenes y verificar el MP4 en una máquina con más CPU; medir el dimensionado del VPS; valorar `num_ctx` menor o cuantización de KV para bajar la RAM.
