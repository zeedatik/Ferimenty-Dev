# Ferimenty.app para Apple Silicon

El bundle contiene el lanzador AppKit, el ejecutable Rust arm64 y el front estático. Al abrir desde Finder, el lanzador inicia el servidor en un puerto disponible de `127.0.0.1` y abre el navegador de sistema. Usa el menú Ferimenty para volver a abrir la interfaz, ver el registro o detener el servidor.

## Construcción local

Desde la raíz del repositorio en una Mac Apple Silicon con herramientas de línea de comandos de Xcode y Rust:

```sh
deploy/macos/build-app.sh
open target/macos/Ferimenty.app
```

El script compila el binario Rust en modo release. Para elegir ubicación usa `--out /ruta/Ferimenty.app`. `--bin /ruta/ferimenty` reutiliza un binario arm64 ya compilado. El paquete resultante se guarda fuera del historial Git. Para distribuirlo públicamente **no habrá firma Developer ID ni notarización** (decisión DD-14 del [plan 18](../../docs/18-plan-suscripcion-referidos-y-proteccion.md), permanente por ahora); quedan pendientes el formato de descarga, el SHA-256 y la firma minisign propia, y se sigue la [guía de instalación sin firma](../../docs/guia-instalacion-sin-firma.md).

## Requisitos de ejecución

- macOS 14 o posterior en Apple Silicon.
- Ollama accesible en el puerto local 11434 y el modelo `qwen3:4b-instruct-2507-q4_K_M`. Abre Ollama y descarga el modelo si aún falta. El modo razonado requiere también `qwen3:4b-thinking-2507-q4_K_M`.
- Brave, Chrome o Chromium para las escenas. Puedes indicar otro binario con `FERIMENTY_CHROMIUM` al lanzar desde Terminal.
- ffmpeg con libass y ffprobe. En Homebrew, el paquete es `ffmpeg-full`. La voz usa `say` y `afconvert` de macOS.

El lanzador usa el perfil `dev-mac`, guarda SQLite, PNG, WAV y MP4 en `~/Library/Application Support/Ferimenty/` y mantiene el último registro en `launcher.log`. El diagnóstico previo informa de herramientas o modelos que requiere el perfil activo.

```sh
target/macos/Ferimenty.app/Contents/MacOS/Ferimenty --check
deploy/macos/smoke-app.sh target/macos/Ferimenty.app
deploy/macos/smoke-app.sh target/macos/Ferimenty.app --render
```

El smoke crea datos temporales. Prueba arranque, front, cierre y que un proyecto se recupera tras reiniciar. Con `--render` usa Brave/Chromium y ffmpeg reales con guion y voz simulados. Valida el MP4 mediante [el verificador de medios](../../scripts/verify-render.py).

El ejecutable empaquetado conserva `mcp-stdio` y los demás subcomandos. Para conectarlo desde otro cliente, usa la ruta absoluta a `Ferimenty.app/Contents/Resources/ferimenty` siguiendo [la guía MCP](../mcp/README.md). Ejecuta el cliente MCP y el panel en carpetas de datos distintas si van a funcionar simultáneamente como procesos separados. En `dev-mac` ambos respetan el mismo turno para Ollama y Chromium, incluso con carpetas de proyectos distintas. [Turno local](../../docs/17-ollama-latencia.md#turno-local-entre-procesos)

## Verificación local del bundle

### Bundle de contrato v6

La Mac M1 de 8 GB construyó el paquete arm64 en modo release desde el código `ae3e87033305e74ed48aedb3d0a793300d95cc85`. La ruta local es `target/macos/Ferimenty-v6-ae3e870.app`. El bundle se conserva fuera del historial Git.

```sh
deploy/macos/build-app.sh --out target/macos/Ferimenty-v6-ae3e870.app
deploy/macos/smoke-app.sh target/macos/Ferimenty-v6-ae3e870.app
```

El smoke fake verificó las arquitecturas arm64 del launcher y del backend, el contrato v6, el front servido desde el bundle, la parada del backend y la recuperación del proyecto SQLite al reiniciar. Este primer smoke usa adaptadores simulados.

### Bundle de contrato v4

En una MacBook Air M1 con 8 GB, el paquete arm64 de contrato v4 pasó el diagnóstico `dev-mac`, el arranque y cierre del servidor incluido y la reapertura de un proyecto desde SQLite. El arranque por defecto informó Ollama, `say`, Brave y ffmpeg. El binario dentro del bundle completó un recorrido MCP stdio con 24 herramientas y 20 momentos en el perfil fake.

La prueba `--render` produjo ocho escenas y un MP4 H.264/AAC de 1080×1920 y 30.366667 s. Los WAV sumaron 30.370250 s. El verificador confirmó duración dentro de un fotograma, cero intervalos negros y subtítulos en tres muestras. Este render usa guion y voz simulados. El ensayo con Ollama y voz real se ejecutó desde la CLI y conserva sus [resultados de medios](../../docs/15-verificacion-medios.md).

El [plan de distribución](../../docs/distribucion.md) explica cómo se aprovecha la memoria unificada de Apple Silicon y el objetivo independiente de Linux.
