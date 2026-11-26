# Distribución de Ferimenty

Ferimenty tiene dos destinos sobre el mismo núcleo Rust (contrato v14). La web para un solo VPS incluirá los modelos integrados y se despliega con Docker: hoy existe un Compose privado verificado en Mac, sin VPS real. La aplicación para Mac corre en el equipo del usuario, con su LLM local en Ollama nativo y con opción de conectar otro cliente mediante MCP (32 herramientas); Windows y Linux nativos no están implementados.

| Destino | Piezas disponibles | Trabajo para la entrega |
| --- | --- | --- |
| Web en Docker y VPS | Imagen y [Compose privado](16-docker-vps.md) con la app, Ollama CPU con Qwen3-4B instruct, voz eSpeak NG, Chromium y FFmpeg con libass; el perfil Linux habilita el listener de contenedor y Compose publica solo en loopback. `docker compose -f deploy/docker/compose.yaml config --quiet` pasa (2026-11-25). | Reconstruir y probar la imagen con el contrato v14, medir Ollama CPU completo (la prueba de 2026-11-23 quedó sin MP4), amd64 y un VPS real. La voz de calidad (Qwen3-TTS con MLX) no aplica en Linux: sigue eSpeak. La publicación web requiere proxy TLS, comunicación interna cifrada y las capas web acordadas. |
| Aplicación para Apple Silicon | El [bundle local arm64](../deploy/macos/README.md) usa el perfil `dev-mac`, diagnostica las dependencias, guarda proyectos en Application Support y abre el front en **una ventana propia** (WKWebView). La voz de calidad se descarga bajo demanda. El MCP por stdio se ejecuta mediante el binario incluido. | La distribución pública es **sin firma ni notarización** (DD-14, permanente por ahora): SHA-256, firma minisign propia, canal oficial único y la [guía de instalación](guia-instalacion-sin-firma.md). Pendientes el formato de descarga, la prueba de actualización de un paquete instalado y verificar a mano el botón rojo, Cmd+W y la descarga por el panel de guardado. |

## Apple Silicon y memoria

La CPU y la GPU integrada de Apple Silicon usan el mismo conjunto de memoria. Ollama admite ambas en los equipos Apple M. Ferimenty aprovecha la inferencia local y un modelo cuantizado de 4B sin exigir una GPU discreta con VRAM propia; la voz Qwen3-TTS usa MLX sobre la misma memoria. El campo `size_vram` de Ollama registra memoria de inferencia y debe interpretarse junto con las métricas del equipo. [Arquitectura Apple Silicon](https://developer.apple.com/videos/play/wwdc2020/10686/) · [Ollama en macOS](https://docs.ollama.com/macos)

`deploy/profiles/dev-mac.toml` configura un solo recurso pesado a la vez (LLM, Chromium o voz) y descarga cada modelo antes de soltar el turno ([diagrama](README.md#turno-pesado-de-recursos-semaphoregate)). Las mediciones del pipeline y las tasas de escenas se registran por ejecución. La Mac M1 usada para desarrollo tiene 8 GB de memoria unificada. El objetivo Linux es ejecutar inferencia con CPU y RAM, cuyo rendimiento debe medirse aparte.

## Voz de calidad: descarga de modelos y requisitos

La voz de calidad (Qwen3-TTS, [VOZ-QWEN-TTS](contratos/VOZ-QWEN-TTS.md)) no viaja dentro del instalador: la app la descarga la primera vez que la persona lo pide, con tamaño y progreso visibles, comprobación SHA-256 por archivo y reanudación.

| Qué | Dónde | Tamaño |
| --- | --- | --- |
| Pesos `Qwen3-TTS-12Hz-0.6B-Base-8bit` | `~/Library/Application Support/Ferimenty/models/` | 1,99 GB |
| Entorno de Python aislado (`uv` + Python 3.12 + 42 paquetes con hash) | `…/Ferimenty/voice-runtime/` | 1,1 GB medido con `du -sh` el 2026-11-25 en esta Mac (475 MB de entorno virtual y 558 MB de caché de `uv`) |
| Voces propias (muestra y registro) | `…/Ferimenty/voces/` | ~1 MB por voz (sin medir en esta sesión) |

- **macOS arm64 (medido):** requiere internet solo para la descarga; después funciona sin conexión. Pico de memoria 5,1 GB mientras se sintetiza; en 8 GB hay que cerrar otras apps (el turno local ya impide Ollama y Chromium a la vez). Sin firma Developer ID: nada que notarizar aparte, el Python y las ruedas se descargan y se verifican por hash.
- **Windows (sin probar):** MLX no aplica. Opciones: `qwen_tts`/`any-tts` en Rust con Candle (CPU o CUDA) o el paquete oficial `qwen-tts` con PyTorch y CUDA. Hay que repetir esta medición y fijar nuevos hashes.
- **Linux y Docker (sin probar):** igual que Windows; en el VPS sin GPU el modelo en CPU será lento. Mientras tanto el sidecar eSpeak (`tools/tts-sidecar/server.py`) sigue siendo el motor del perfil Docker.

## Docker y VPS

La configuración vive en `deploy/docker/` (`Dockerfile`, `Dockerfile.tts`, `compose.yaml`) y los perfiles Linux en `deploy/profiles/docker.toml` y `docker-smoke.toml`. Comandos, servicios, límites y lo verificado en [Docker VPS](16-docker-vps.md). El arranque usa los flags reales `--profile`, `--data-dir` y `--front-dir`, y la salud se comprueba con `GET /api/salud`.

El servicio LLM del Compose descarga `qwen3:4b-instruct-2507-q4_K_M`; el modo razonado requiere descargar además `qwen3:4b-thinking-2507-q4_K_M` y un perfil local (procedimiento en el documento enlazado). TwIL-8B queda fuera (descartado por ahora, ver [16](16-evaluacion-twil-local.md)). El TTS de Linux es el sidecar eSpeak NG ([`tools/tts-sidecar`](../tools/tts-sidecar/README.md)); Qwen3-TTS en Linux y Docker no se ha probado.

Pendiente antes de una versión pública: construir y verificar la imagen con el contrato v14, completar la medición de Ollama CPU con un MP4 final, restringir la salida de red del servicio `app` y medir latencia, RAM y concurrencia en el VPS con [el plan de benchmarks](08-plan-de-benchmarks.md). Las capas de [arquitectura web](04-arquitectura.md) y [seguridad](06-plan-de-seguridad.md) (proxy TLS, mTLS interno) siguen como diseño.

## Construcción y ejecución en Mac

`deploy/macos/build-app.sh` compila y construye `target/macos/Ferimenty.app`. El [manual del bundle](../deploy/macos/README.md) describe el arranque, el diagnóstico, los datos y el smoke. Para desarrollo, el mismo núcleo se ejecuta desde la raíz del repositorio.

```sh
cargo build --locked --release -p ferimenty
target/release/ferimenty serve --profile dev-mac --front-dir front
```

El perfil usa Ollama y sus modelos configurados, la voz Qwen3-TTS (con `say` como respaldo mientras no se descargue el modelo), un navegador Chromium y ffmpeg con libass. Desde el repositorio, la [guía MCP](../deploy/mcp/README.md) explica los transportes locales y la configuración del cliente. Revisa el [registro de continuidad](continuidad.md) antes de iniciar la siguiente fase de empaquetado.

## Ventana propia de la app local

`Ferimenty.app` abre el front en una ventana nativa (WKWebView) y no en el navegador. Cerrarla detiene el servidor. El user-agent lleva `FerimentyApp/<versión>` y el front muestra una insignia «Local» para distinguirlo de la web futura. Windows y Linux usarían `wry` (WebView2 y WebKitGTK) con los mismos contratos; el plan está en el [manual del bundle](../deploy/macos/README.md#windows-y-linux-plan-sin-implementar). No se ha implementado.
