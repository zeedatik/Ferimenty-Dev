# Distribución de Ferimenty

Ferimenty tendrá dos entregas sobre el mismo núcleo Rust. La web para un solo VPS incluirá los modelos integrados y se desplegará con Docker. La aplicación para Mac correrá en el equipo del usuario, con su LLM local y con opción de conectar otro cliente mediante MCP.

| Destino | Piezas disponibles | Trabajo para la entrega |
| --- | --- | --- |
| Web en Docker y VPS | El binario Rust sirve la API, SSE, el front y los archivos del proyecto. Están disponibles los adaptadores de Ollama, TTS HTTP, Chromium y ffmpeg. | Empaquetar imagen y Compose, crear perfil Linux con TTS real, fijar navegador/modelos, configurar volúmenes y ejecutar el pipeline en Linux sin GPU dedicada. La publicación web requiere proxy TLS, comunicación interna cifrada y las capas web acordadas. |
| Aplicación para Apple Silicon | El [bundle local arm64](../deploy/macos/README.md) usa el perfil `dev-mac`, diagnostica las dependencias, guarda proyectos en Application Support y abre el front en el navegador de sistema. El MCP por stdio se ejecuta mediante el binario incluido. | La distribución pública es **sin firma ni notarización** (DD-14, permanente por ahora): SHA-256, firma minisign propia, canal oficial único y la [guía de instalación](guia-instalacion-sin-firma.md). Pendientes el formato de descarga y la prueba de actualización de un paquete instalado. |

## Apple Silicon y memoria

La CPU y la GPU integrada de Apple Silicon usan el mismo conjunto de memoria. Ollama admite ambas en los equipos Apple M. Ferimenty aprovecha la inferencia local y un modelo cuantizado de 4B sin exigir una GPU discreta con VRAM propia. El campo `size_vram` de Ollama registra memoria de inferencia y debe interpretarse junto con las métricas del equipo. [Arquitectura Apple Silicon](https://developer.apple.com/videos/play/wwdc2020/10686/) · [Ollama en macOS](https://docs.ollama.com/macos)

`deploy/profiles/dev-mac.toml` configura un solo recurso pesado a la vez y descarga el modelo entre etapas. Las mediciones del pipeline y las tasas de escenas se registran por ejecución. La Mac M1 usada para desarrollo tiene 8 GB de memoria unificada. El objetivo Linux es ejecutar inferencia con CPU y RAM, cuyo rendimiento debe medirse aparte.

## Voz de calidad: descarga de modelos y requisitos

La voz de calidad (Qwen3-TTS, [VOZ-QWEN-TTS](contratos/VOZ-QWEN-TTS.md)) no viaja dentro del instalador: la app la descarga la primera vez que la persona lo pide, con tamaño y progreso visibles, comprobación SHA-256 por archivo y reanudación.

| Qué | Dónde | Tamaño |
| --- | --- | --- |
| Pesos `Qwen3-TTS-12Hz-0.6B-Base-8bit` | `~/Library/Application Support/Ferimenty/models/` | 1,99 GB |
| Entorno de Python aislado (`uv` + Python 3.12 + 42 paquetes con hash) | `…/Ferimenty/voice-runtime/` | unos 0,6 GB (por medir) |
| Voces propias (muestra y registro) | `…/Ferimenty/voces/` | ~1 MB por voz |

- **macOS arm64 (medido):** requiere internet solo para la descarga; después funciona sin conexión. Pico de memoria 5,1 GB mientras se sintetiza; en 8 GB hay que cerrar otras apps (el turno local ya impide Ollama y Chromium a la vez). Sin firma Developer ID: nada que notarizar aparte, el Python y las ruedas se descargan y se verifican por hash.
- **Windows (sin probar):** MLX no aplica. Opciones: `qwen_tts`/`any-tts` en Rust con Candle (CPU o CUDA) o el paquete oficial `qwen-tts` con PyTorch y CUDA. Hay que repetir esta medición y fijar nuevos hashes.
- **Linux y Docker (sin probar):** igual que Windows; en el VPS sin GPU el modelo en CPU será lento. Mientras tanto el sidecar eSpeak (`tools/tts-sidecar/server.py`) sigue siendo el motor del perfil Docker.

## Docker y VPS

La configuración de Docker y el perfil Linux deben incorporarse al repositorio. El [Dockerfile ilustrativo](14-plan-construccion-nucleo.md#53-dockerfile-multi-arch-para-la-vps-solo-definir-no-se-construye-en-el-núcleo) orienta el empaquetado. Antes de convertirlo en una imagen ejecutable se debe resolver el acceso desde el proxy al listener de Ferimenty en una red privada, alinear el arranque con los flags reales `--profile`, `--data-dir` y `--front-dir`, y verificar la salud con el endpoint disponible. El código local actual limita el listener a loopback.

El servicio LLM del Compose debe habilitar `qwen3:4b-instruct-2507-q4_K_M` y, para el modo razonado, `qwen3:4b-thinking-2507-q4_K_M`. TwIL-8B queda fuera (descartado por ahora, ver [16](16-evaluacion-twil-local.md)). El TTS real de Linux sigue sin implementar: solo existe el contrato del [sidecar](../tools/tts-sidecar/README.md); la Mac usa `say`.

La primera prueba de empaquetado debe generar y descargar un MP4 dentro de Docker usando un volumen persistente. Para una versión pública se necesitan las capas de [arquitectura web](04-arquitectura.md) y [seguridad](06-plan-de-seguridad.md), además de medir latencia, RAM y concurrencia en el VPS con [el plan de benchmarks](08-plan-de-benchmarks.md).

## Construcción y ejecución en Mac

`deploy/macos/build-app.sh` compila y construye `target/macos/Ferimenty.app`. El [manual del bundle](../deploy/macos/README.md) describe el arranque, el diagnóstico, los datos y el smoke. Para desarrollo, el mismo núcleo se ejecuta desde la raíz del repositorio.

```sh
cargo build --locked --release -p ferimenty
target/release/ferimenty serve --profile dev-mac --front-dir front
```

El perfil usa Ollama y sus modelos configurados, `say`, un navegador Chromium y ffmpeg con libass. Desde el repositorio, la [guía MCP](../deploy/mcp/README.md) explica los transportes locales y la configuración del cliente. Revisa el [registro de continuidad](continuidad.md) antes de iniciar la siguiente fase de empaquetado.

## Ventana propia de la app local

`Ferimenty.app` abre el front en una ventana nativa (WKWebView) y no en el navegador. Cerrarla detiene el servidor. El user-agent lleva `FerimentyApp/<versión>` y el front muestra una insignia «Local» para distinguirlo de la web futura. Windows y Linux usarían `wry` (WebView2 y WebKitGTK) con los mismos contratos; el plan está en el [manual del bundle](../deploy/macos/README.md#windows-y-linux-plan-sin-implementar). No se ha implementado.
