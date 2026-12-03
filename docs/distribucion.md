# Distribución de Ferimenty

El sitio de cuentas y la aplicación de escritorio tienen procesos distintos. El sitio sirve HTML y JavaScript estáticos y Ferimenty Cloud valida en Rust con Axum y MongoDB. La app y MCP usan el mismo generador Rust con SQLite, modelos del equipo, captura Chromium y FFmpeg.

| Destino | Estado | Pendiente |
| --- | --- | --- |
| Web de cuentas | Registro, sesión, recuperación, equipos, soporte, canjes y suscripción pasan por el backend Rust. Pruebas locales con MongoDB y proveedor de pagos simulado. | Configurar el dominio, el túnel y los proveedores reales. La etapa actual de publicación se limita a cuentas, soporte y pagos. |
| Apple Silicon | La [versión de escritorio](../deploy/macos/README.md#construcción-local) se entrega en `releases/Mac/Ferimenty.app`. Bundle nativo con WKWebView y HTTPS local. Ollama y voz viven en el equipo. Perfil `dev-mac` verificado. | Integrar cuenta y almacén seguro en la app instalada. |
| Windows | Comparte el núcleo Rust y el adaptador Chromium contempla Edge, Chrome y Brave. El frontend de cuentas ya se usa en el navegador. | Compilar y ejecutar nativamente, empaquetar, disponer de motor de voz compatible y conectar las funciones propias de Windows. |

El generador del [Compose experimental](16-docker-vps.md) queda como ensayo histórico de render en Linux. La publicación de cuentas no requiere Ollama, motores de voz ni procesamiento de videos en el servidor.

## Carpeta local de releases

La carpeta `releases/` concentra las entregas locales. Cada subcarpeta conserva los artefactos actuales de su destino.

| Carpeta | Entrega |
| --- | --- |
| `Mac/` | `Ferimenty.app` |
| `Web/` | Sitio estático generado desde `web/public/` |
| `Windows/` | Reservada para el instalador de Windows |

Las capturas y los resultados de verificación se conservan en `pruebas/`.

## Modelos y configuración de escritorio

El diseño de escritorio usa Ollama nativo en Windows y macOS. En macOS ya está probado. La detección arranca por el perfil explícito, luego por `OLLAMA_HOST` en modo auto y finalmente por el puerto 11434 cuando no hay dirección. `ferimenty check-llm --profile RUTA` prueba el catálogo de modelos del puerto configurado sin cargar pesos. El mismo TOML sirve al arranque de la ventana de Mac y a `mcp-stdio`. La ventana muestra Ollama, modelos por función y estado del modelo de voz en **Servicios**. Finder toma el `perfil.toml` guardado en Application Support. [Guía web](../web/src/pages/modelo-local.html) · [Guía MCP](../deploy/mcp/README.md#conectar-y-guardar-un-ollama-asignado).

Para llevar el flujo de NextHelp a Windows y completar la configuración:

1. **Detección de servicio y recomendación.** Reutilizar Ollama instalado y comprobar qué proceso tiene el puerto al detectarlo automáticamente. Si Ferimenty lo arranca, debe usar un puerto local libre y conservar la dirección elegida. El instalador y la pantalla de configuración deben distinguir Ollama instalado, en ejecución y con modelos disponibles. La recomendación depende de RAM disponible, GPU y VRAM utilizable, arquitectura, disco libre y una prueba breve del modelo para guion e ilustración. La tabla de RAM de NextHelp se calibró para Macs y su carga de reuniones.
2. **Proveedor manual.** Guardar proveedor, tipo de API, URL base y modelos por función. Permitir una prueba explícita de conectividad y de salida estructurada antes de aplicar cambios. El adaptador Ollama actual habla su API nativa. Un servidor local que solo implemente `/v1/chat/completions` necesita un adaptador que conserve el contrato del generador. Si el proveedor lleva credenciales, se guardan en el almacén seguro del sistema. La web documenta la conexión y MCP indica cómo guardar y verificar el perfil autorizado.
3. **Salud y Quick Setup.** Configuración debe separar conexión, modelos disponibles y capacidad de ejecutar guion, ilustración, voz, captura y render. Quick Setup presenta acciones, origen y espacio estimado, espera autorización y reutiliza lo que ya existe. En Windows usaría el instalador oficial de Ollama y comprobaría la identidad firmada del archivo. Los modelos se descargan por su identificador del catálogo aprobado. El asistente muestra progreso, admite cancelar y aplica el perfil cuando las comprobaciones pasan. [Ollama para Windows](https://docs.ollama.com/windows) · [Catálogo local de modelos](https://docs.ollama.com/api/tags).
4. **Cuenta y pagos.** El navegador abre el sitio oficial por HTTPS. Desktop consulta el estado firmado del backend y muestra éxito, rechazo, vencimiento o pendiente. El pago se acredita al confirmar el proveedor en el servidor. La integración nativa debe guardar la sesión en Keychain o Credential Manager.

## Backend, web y actualizaciones en la empresa

La infraestructura de publicación se planifica sobre la PC de la empresa, con el sitio y la API del mismo origen HTTPS detrás de Cloudflare Tunnel. El túnel conecta al origen por HTTPS con validación de certificado. El [procedimiento de Cloud](../deploy/cloud/README.md#alojamiento-en-la-pc-de-la-empresa) cubre puertos privados, costos del túnel, condiciones de los archivos grandes y requisitos antes de publicar. Los proyectos y modelos de macOS permanecen en Application Support.

El [manifiesto para actualizaciones](../deploy/cloud/README.md#publicar-el-manifiesto-de-actualizaciones) ya se puede firmar y validar en el puesto de publicación. El [launcher macOS](../deploy/macos/README.md#actualización-desde-el-servidor-propio) verifica y descarga el ZIP en compilaciones configuradas y pide confirmación para instalar y reiniciar. Falta comprobar el relanzamiento desde el dominio de publicación y construir el instalador y actualizador de Windows.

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

Esta sección conserva el ensayo histórico de render en Docker.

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
