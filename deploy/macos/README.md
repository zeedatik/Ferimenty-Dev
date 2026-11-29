# Ferimenty.app para Apple Silicon

El bundle contiene el lanzador AppKit, el ejecutable Rust arm64 y el front estático. Al abrir desde Finder, el lanzador inicia el servidor en un puerto disponible de `127.0.0.1` y muestra el front en **una ventana propia** (WKWebView dentro de una NSWindow, sin barra de URL ni pestañas). No abre el navegador de sistema. Cerrar la ventana (botón rojo o Cmd+W) termina la aplicación y detiene el servidor. Para volver a abrirla se inicia Ferimenty de nuevo o, mientras la app siga en el Dock, se usa «Abrir Ferimenty» (Cmd+N).

## Ventana nativa

- **Tamaño y posición.** AppKit los recuerda con el nombre `FerimentyMain` (mínimo 760×560).
- **Menú.** Ferimenty (acerca de, abrir, ver registro, ocultar, salir), Edición (necesaria para copiar y pegar en los campos), Ver (recargar, pantalla completa) y Ventana.
- **Enlaces externos.** Todo lo que no sea el servidor local (`http`, `https`, `mailto`, `target="_blank"`) se abre en el navegador de sistema. La ventana no navega fuera del front.
- **Descargas.** El MP4, las variantes y los PNG usan `<a download>`. El lanzador responde con un panel «Guardar» que empieza en Descargas y, al terminar, muestra el archivo en Finder.
- **Subida de archivos.** `<input type="file">` abre un `NSOpenPanel`. El front actual no lo usa; queda cubierto para la subida de muestras de voz futura.
- **Eventos en vivo (SSE).** `EventSource` funciona sobre `http://127.0.0.1`. `Info.plist` declara `NSAllowsLocalNetworking`.
- **Insignia «Local».** El lanzador añade `FerimentyApp/<versión>` al user-agent. El front lo detecta (`front/js/nucleo/entorno.js`), marca `<html data-entorno="local">` y muestra la insignia junto al nombre. No muestra puerto ni URL.
- **Icono.** `deploy/macos/Ferimenty.icns` se generó desde `front/assets/favicons/favicon.svg` (SVG a 1024 px con `qlmanage`, `sips` por tamaño y `iconutil`).
- **Sin ventana.** `--no-browser` (o `--no-window`) arranca solo el servidor, como usa el smoke.
- **Límite conocido.** Cada arranque usa un puerto distinto, así que `localStorage` del front no persiste entre sesiones (el front no depende de él).

## Voz de calidad y réplica de voz

`dev-mac` usa `[tts] adapter = "qwen"` con respaldo `say`. La primera vez, el selector de voz del front ofrece «Descargar el modelo de voz» (1,99 GB, con progreso y cancelación) y prepara un Python aislado en `~/Library/Application Support/Ferimenty/voice-runtime`. Hasta entonces suena `say`, rotulada «calidad básica». El servicio de voz es un proceso hijo de `ferimenty serve`: se detiene al descargar el turno, tras 120 s sin uso y cuando el lanzador cierra la app (vigila a su proceso padre). El diagnóstico `--check` no exige el modelo. Si cambias `--data-dir`, fija `FERIMENTY_VOICE_HOME` para reutilizar los pesos. Detalles: [VOZ-QWEN-TTS](../../docs/contratos/VOZ-QWEN-TTS.md). El selector de archivos del lanzador (`NSOpenPanel`) ya cubre la subida de la muestra; la ventana nativa con la subida **no se probó a mano** (sí el front contra el mock y la API real).

## Windows y Linux (plan, sin implementar)

La ventana propia es solo de macOS. Para los otros destinos el plan es un lanzador Rust pequeño con [`wry`](https://github.com/tauri-apps/wry) y [`tao`](https://github.com/tauri-apps/tao), que usa WebView2 en Windows y WebKitGTK en Linux. Arrancaría `ferimenty serve --bind 127.0.0.1:0`, esperaría la línea «Ferimenty disponible en», abriría la ventana y detendría el servidor al cerrarla. Cada plataforma replicaría los mismos contratos: user-agent con `FerimentyApp/<versión>`, enlaces externos al navegador del sistema, diálogo de guardado para las descargas (`with_download_started_handler`) y recuerdo de tamaño y posición en la carpeta de datos. Requisitos y riesgos: WebView2 Runtime en Windows 10 (viene en Windows 11) y `webkit2gtk-4.1` en Linux. Pendiente verificar que SSE y la descarga con `Content-Disposition` se comportan igual en cada motor.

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
- ffmpeg con libass y ffprobe. En Homebrew, el paquete es `ffmpeg-full`.
- Voz de calidad (opcional, bajo demanda). Medido en una Mac de 8 GB: hay que cerrar otras apps durante la síntesis (pico de 5,1 GB); no se midió con menos memoria. Requiere internet solo para la descarga de los pesos de Qwen3-TTS (**1,99 GB**, con SHA-256 por archivo) y del entorno de Python aislado (`uv`, Python 3.12 y 42 paquetes con hash; 1,1 GB en disco en la Mac de pruebas, de ellos 558 MB de caché de `uv`). El Python del sistema no se usa ni se modifica. Sin el modelo, la voz es `say` (con `afconvert` de macOS) rotulada «calidad básica». Detalle de qué se descarga y dónde: [distribución](../../docs/distribucion.md#voz-de-calidad-descarga-de-modelos-y-requisitos).
- Espacio en disco: el bundle ocupa 35 MB; datos y modelos viven en `~/Library/Application Support/Ferimenty/` (los pesos de voz, 1,99 GB, en `models/`).

El lanzador usa el perfil `dev-mac`, guarda SQLite, PNG, WAV y MP4 en `~/Library/Application Support/Ferimenty/` y mantiene el último registro en `launcher.log`. El diagnóstico previo informa de herramientas o modelos que requiere el perfil activo.

```sh
target/macos/Ferimenty.app/Contents/MacOS/Ferimenty --check
deploy/macos/smoke-app.sh target/macos/Ferimenty.app
deploy/macos/smoke-app.sh target/macos/Ferimenty.app --render
```

El smoke crea datos temporales. Prueba arranque, front, cierre y que un proyecto se recupera tras reiniciar. No abre la ventana (usa `--no-browser`): la ventana se verifica a mano con el procedimiento de abajo. Con `--render` usa Brave/Chromium y ffmpeg reales con guion y voz simulados. Valida el MP4 mediante [el verificador de medios](../../scripts/verify-render.py).

El ejecutable empaquetado conserva `mcp-stdio` y los demás subcomandos. Para conectarlo desde otro cliente, usa la ruta absoluta a `Ferimenty.app/Contents/Resources/ferimenty` siguiendo [la guía MCP](../mcp/README.md). Ejecuta el cliente MCP y el panel en carpetas de datos distintas si van a funcionar simultáneamente como procesos separados. En `dev-mac` ambos respetan el mismo turno para Ollama y Chromium, incluso con carpetas de proyectos distintas. [Turno local](../../docs/17-ollama-latencia.md#turno-local-entre-procesos)

## Verificación local del bundle

### Identidad visual y marca en el bundle v15 (2026-11-28)

Release arm64 instalado en `target/macos/Ferimenty.app`. Pasaron el smoke `fake` y el diagnóstico `dev-mac`. El backend usa identidad visual de la memoria, limita el catálogo de respaldo y quema la marca del perfil en el video. SHA-256 `1ae667314b593fe05b4cba53accdf7f63cda386d27e15f8d82ddab1de5c8f17c`. La versión anterior quedó en `target/macos/Ferimenty-anterior-d70b2e7.app`. [Pruebas locales](../../docs/continuidad.md#identidad-visual-exportación-y-cuentas-locales-2026-11-28).

### Relaciones físicas y objetos en el bundle v15 (2026-11-28)

La versión release arm64 está instalada en `target/macos/Ferimenty.app`. Pasaron el smoke `fake` y el diagnóstico `dev-mac`. SHA-256 del backend `f622944b956c93065d5ebbcaceea51c47cfd36d2fac46e2e5e4209a87df10d35`. La versión anterior quedó en `target/macos/Ferimenty-anterior-9dcd3e1.app`. [Pruebas y capturas](../../docs/continuidad.md#relaciones-físicas-en-el-plano-2026-11-28).

### Profundidad de la historia en el bundle v15 (2026-11-28)

El bundle release arm64 está instalado en `target/macos/Ferimenty.app`. Pasaron el smoke `fake` y el diagnóstico `dev-mac`. El SHA-256 del backend instalado es `0d135af92f598b1cd97e0b4dd65821112f4b4f6fd5142bf982399cabd2f73257`. La versión anterior quedó en `target/macos/Ferimenty-anterior-785c4a1.app`. [Pruebas de guion e ilustración](../../docs/continuidad.md#profundidad-de-la-historia-y-thinking-visual-2026-11-28).

### Familias visuales y Pixel retro en el bundle v15 (2026-11-28)

El bundle release arm64 de desarrollo está instalado en `target/macos/Ferimenty.app` y ofrece Pixel retro en proyectos nuevos. Pasaron el smoke `fake` y el diagnóstico `dev-mac`. El SHA-256 del backend instalado es `786151dc501c3d1447175409e19dafe6a6690178200be4f562fc426a1e170971`. El paquete anterior quedó en `target/macos/Ferimenty-anterior-71fbf96.app`. [Matriz, pruebas y capturas](../../docs/continuidad.md#familias-visuales-y-pixel-retro-2026-11-28).

### Consistencia entre estilos en el bundle v15 (2026-11-28)

El bundle release arm64 está instalado en `target/macos/Ferimenty.app`. Pasaron el smoke `fake` y el diagnóstico `dev-mac`. El SHA-256 del backend instalado es `bddf74c31576a9542420bb454eb1895acedb884223e99713a517d5aee40a1605`. El paquete anterior quedó en `target/macos/Ferimenty-anterior-146db92.app`. [Matriz, muestras y exportaciones](../../docs/continuidad.md#consistencia-narrativa-entre-presets-2026-11-28).

### Ambiente narrativo en el bundle v15 (2026-11-27)

El bundle release arm64 quedó en `target/macos/Ferimenty.app`. Pasaron el smoke con el perfil `fake` y el diagnóstico `dev-mac`. El SHA-256 del backend instalado es `9d5995aac8d0b2a0be813a034a01592e6cc87df44a0473d23e21bce8c9dddc48`. La versión anterior quedó en `target/macos/Ferimenty-anterior-cbac0ad.app`. [Capturas y pruebas](../../docs/continuidad.md#ambientes-y-detalle-moderado-en-stickman-2026-11-27).

### Objetos ilustrados en el bundle v15 (2026-11-27)

El bundle release arm64 está instalado en `target/macos/Ferimenty.app` y pasó el smoke `fake` y el diagnóstico `dev-mac`. El SHA-256 del backend instalado es `4d534a102d5bde4bc8a887073ba10102a59c6fe06262754da88d614179c16a97`. La versión anterior quedó en `target/macos/Ferimenty-anterior-a824ab0.app`. [Pruebas de ilustración](../../docs/continuidad.md#objetos-ilustrados-en-stickman-2026-11-27).

### Encuadres narrativos en el bundle v15 (2026-11-27)

El bundle release arm64 quedó instalado en `target/macos/Ferimenty.app`. Pasaron `deploy/macos/smoke-app.sh` con el perfil `fake` y el diagnóstico `--check --profile dev-mac`. El SHA-256 del backend es `e25936cbbf846a0ab065e2f971a60e6ac1bc81bda7e01f438205c4f5027d076b`. La versión anterior quedó en `target/macos/Ferimenty-anterior-cedde09.app`. [Prueba de encuadres con el modelo local](../../docs/continuidad.md#encuadres-con-narraciones-nuevas-2026-11-27).

### Continuidad visual en el bundle v15 (2026-11-27)

La instalación habitual `target/macos/Ferimenty.app` incluye las referencias visuales a sujetos recurrentes, la gráfica ascendente y la expresión de alivio. Pasaron el smoke arm64 y el diagnóstico `dev-mac`. El SHA-256 del backend instalado es `d5cec55363ee14f94db7b409f58b373dce6a38c103a1cd921abadd50e0918ad1`. La copia de `9517275` está en `target/macos/Ferimenty-anterior-9517275.app`. [Pruebas de continuidad](../../docs/continuidad.md#continuidad-visual-y-reacción-al-desenlace-2026-11-27).

### Prioridad visual en el bundle v15 (2026-11-27)

La instalación habitual `target/macos/Ferimenty.app` incluye la revisión de objetivos narrados y la composición vertical que separa el prop protagonista del reparto. Pasaron el smoke del bundle arm64 y el diagnóstico `dev-mac`. El SHA-256 del backend instalado es `2efb4124111b4e48764151c99f6b5d9da24bafeb0c15ecba7e2fed4f39504943`. La copia anterior quedó en `target/macos/Ferimenty-anterior-criterio.app`. [Pruebas de fidelidad](../../docs/continuidad.md#prioridad-del-elemento-que-cuenta-el-plano-2026-11-27).

### Autoría contextual en el bundle v15 (2026-11-27)

La instalación habitual `target/macos/Ferimenty.app` incluye la guía compartida de dirección, el aislamiento del contexto del plano y el modo de dos etapas preseleccionado. La copia del 26 de noviembre está en `target/macos/Ferimenty-anterior-ff51072.app`.

La compilación release arm64 pasó `smoke-app.sh` con el perfil `fake` y el diagnóstico `--check --profile dev-mac`. El SHA-256 del backend instalado es `3be46fceacadeeb541bccd7948e7008d2050aee48731fc581299cabb7c47fa6f`. [Registro del cambio](../../docs/continuidad.md#dirección-contextual-a-partir-de-un-video-real-2026-11-27).

### Bundle de contrato v15 (2026-11-26)

La instalación local `target/macos/Ferimenty.app` se construyó en release para arm64 desde `ff51072`. Incluye la densidad de escenas y la autoría local de planos de contexto y detalle. El bundle anterior está en `target/macos/Ferimenty-anterior-v14.app`.

En macOS 26.6.2, `--check --profile dev-mac` informó «Requisitos disponibles». El smoke comprobó el lanzador, el front, el cierre del servidor y la persistencia de SQLite. Con `--render`, Brave y FFmpeg produjeron un MP4 de ocho escenas y 49,267 s con guion y voz simulados. El verificador de medios aprobó los cinco controles. La prueba se ejecutó en modo sin ventana. El SHA-256 del backend empaquetado es `19148332d83f91ac7f4406fbf245d50bc22ce24b3097abb022727d035760a834`.

### Bundle de contrato v14 (2026-11-25)

Construido desde el código de `main` en `668c1c2` (los commits posteriores de la rama de conciliación solo tocan documentación) en la MacBook Air M1 de 8 GB (macOS 26.6.2, Rust 1.99.1, Brave 158.1.100.58, FFmpeg 9.1). Bundle arm64 en modo release de 35 MB, con la ventana nativa descrita arriba y el Python de la voz **fuera del bundle** (se instala bajo demanda en Application Support).

```sh
deploy/macos/build-app.sh --bin RUTA/release/ferimenty --out RUTA/Ferimenty-v14.app
RUTA/Ferimenty-v14.app/Contents/MacOS/Ferimenty --check
deploy/macos/smoke-app.sh RUTA/Ferimenty-v14.app
deploy/macos/smoke-app.sh RUTA/Ferimenty-v14.app --render
```

Resultado: `--check` con el perfil `dev-mac` informó «Requisitos disponibles». `smoke-app.sh` verificó la arquitectura arm64 del lanzador y del backend, `ferimenty 0.1.0 (contract v14)`, el front empaquetado, el cierre del servidor y que el SQLite persiste al reiniciar. Con `--render` (Brave y FFmpeg reales, guion y voz simulados) `verify-render.py` dio verdaderos los cinco controles (códec y resolución, duración dentro de un fotograma, número de escenas, sin negro y subtítulos quemados). **No se verificó a mano** abrir la ventana ni cerrarla con el botón rojo o Cmd+W, ni la descarga por el panel de guardado, ni la descarga del modelo de voz desde la ventana (el smoke usa `--no-browser`). Los apartados siguientes son históricos y conservan lo medido en su fecha.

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

### Verificar la ventana (2026-11-23)

```sh
deploy/macos/build-app.sh --out /ruta/Ferimenty.app
open /ruta/Ferimenty.app          # ventana nativa, sin pestaña de navegador
pgrep -fl 'Ferimenty.app/Contents/Resources/ferimenty serve'   # servidor vivo
osascript -e 'tell application "Ferimenty" to quit'            # o cerrar la ventana
pgrep -fl 'Ferimenty.app/Contents/Resources/ferimenty serve'   # sin resultados
```
