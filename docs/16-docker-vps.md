# Ferimenty en Docker para Linux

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
