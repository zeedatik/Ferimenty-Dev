# Latencia y presupuesto de Ollama

> **Estado a 2026-11-25 (contrato v14).** El turno pesado ya cubre tres recursos: `llm`, `chromium` y `tts` (`crates/ferimenty-app/src/gate.rs`, `uses_host_turn`); la etapa de voz y la vista previa descargan el modelo de voz antes de soltar el turno ([diagrama](README.md#turno-pesado-de-recursos-semaphoregate)). `dev-mac` usa `keep_alive = "5m"`. **El verificador `node scripts/tests/host-turn.mjs RUTA_BINARIO` ya no pasa:** el 2026-11-25, con el binario v14 de depuración en macOS arm64, el trabajo de guion del MCP falla con «el guion es demasiado corto o está vacío (mínimo 20 palabras)» (el borrador simulado tiene 23 palabras, así que la causa no se diagnosticó; la hipótesis es que el Ollama simulado del script no refleja el flujo de v8 con escritor, crítico y extractor de memoria). El script no se actualizó (pendiente); las pruebas Rust de `ferimenty-app` no dependen de él.

La referencia local `NH-Dev-main.zip` se revisó estáticamente. Su SHA-256 es `05a50fc457bd3a72d6913c56d1862d856d3d2af7c897570aa271cd0ce05c1e93`. NextHelp es una aplicación Swift para macOS que responde sobre transcripciones. Las duraciones de sus temporizadores son valores de código. El ZIP no aportó una corrida con el mismo hardware, modelo y carga de Ferimenty.

| Técnica de NextHelp | Evidencia en el ZIP | Aplicación a Ferimenty |
|---|---|---|
| Contexto y salida por tarea | `MeetingAssistant/Core/Domain/Settings.swift:79–111` usa 4096 por defecto y conserva la misma ventana entre modos. `Core/Application/AssistantService.swift:36–47,223–240,308–320` reserva 220/450/700 tokens según la interacción, hasta 1500 en Razonar, más margen del prompt. Limita la ventana por capacidad declarada si la conoce. | Límites optativos por rol. El guion y el segmentador conservan sus presupuestos históricos mientras se compara un ajuste en escenas. Mantener la misma ventana en autor y corrector evita un cambio de contexto dentro de la fase de escenas. |
| Recorte de texto por prioridad | `Core/Domain/ContextBudget.swift:3–12,73–150` estima tres caracteres por token en español y protege sistema/pregunta frente a notas de menor prioridad. `Core/Application/MemoryService.swift:104–128,173–193` resume por marca de avance y cancela el fondo ante una consulta. | Preservar narración, esquema y restricciones. Si un corpus real rebasa la ventana, medir tokenización y recortar sólo material opcional. La memoria de reuniones en SQLite, FTS y embeddings no es necesaria para un pipeline con guion, beats y recursos ya persistidos. |
| Residencia ligada a RAM | `Core/Domain/Settings.swift:187–230` fija ≤8.5 GiB, 5 min, un modelo y calentamiento único. El perfil intermedio usa 15 min, 2 modelos y latido de 10 min. El alto usa 30 min, latido de 20 min y deja el límite al daemon. `Services/OllamaRuntime.swift:280–304` configura Flash Attention, caché KV `q8_0` cuando se activa y el límite de modelos del daemon. | Comparar residencia sólo dentro de la etapa del LLM y descargar a la salida del turno antes de Chromium. El latido entre trabajos competiría con la captura y con otros procesos en 8 GiB. El control de la caché KV corresponde al daemon y requiere medir por plataforma. |
| Tiempos reales, capacidad y prioridad | `Adapters/LLM/OllamaAdapters.swift:53–97,206–219` cachea `/api/show`, espera 5 s antes de reintentar, precarga con un token y lee carga, prefilling y generación. `Core/Application/AssistantService.swift:455–463` mide TTFT y tokens/s con registros numéricos. `Services/LiveTranslator.swift:492–502` cede el modelo en pasos de 800 ms hasta ~60 s. | Separar carga, prefilling y tiempo de generación al perfilar. La preempción por interfaz de NextHelp responde a una interacción distinta del turno de medios de Ferimenty. Ferimenty conserva el budget forcing del mismo modelo y el estado de cada etapa. |
| Voz y tiempos de audio | `MeetingAssistant/LiveTranscriber.swift:442–451,500–509,624–641` usa STT local con SpeechAnalyzer/SpeechTranscriber en macOS 26+ y SFSpeechRecognizer on-device antes de esa versión. Consolida líneas tras 1.4 s de pausa o las fuerza a 3.5 s. El reconocimiento antiguo se reinicia alrededor de un minuto. `MicCaptureService.swift:128` programa reinicio del motor con 500 ms. | Son tecnologías de captura y reconocimiento. Ferimenty requiere síntesis de narración, duración del WAV, alineación y subtítulos. Ninguno de esos tiempos es un benchmark de TTS o una razón para cambiar los adaptadores de voz. |

Las rutas abreviadas tienen como base `NH-Dev-main/MeetingAssistant/` en el ZIP. El plan de recursos de NextHelp aplaza trabajo de fondo ante presión de memoria o temperatura seria. Su límite de caracteres de razonamiento usa respaldo; Ferimenty mantiene la segunda generación del **mismo** modelo al tope.

## Ajustes por rol

El perfil conserva `[llm].num_ctx` y acepta una tabla opcional `llm.role_limits` con `script_writer`, `critic`, `segmenter`, `scene_author` y `scene_fixer`. Cada rol admite `num_ctx` y `max_output_tokens` como enteros positivos. `max_output_tokens` reduce el máximo pedido por el caso de uso cuando el perfil lo especifica. El presupuesto de razonamiento sigue separado. Los dos pasos de thinking comparten `num_ctx` y la llamada final usa el tope visible.

El director de escena (v7) comparte el `num_ctx` de `scene_author` (otro valor recargaría el modelo entre etapas) y no hereda su tope de salida. `dev-mac` usa `keep_alive = "5m"`: con `"0"` Ollama descargaba el modelo tras cada petición y cada llamada pagaba la carga; la descarga entre etapas la hace el turno pesado con verificación.

Los perfiles distribuidos conservan sus valores anteriores. El siguiente ejemplo configura una **candidata experimental**. La prueba de escenas más reciente usó 6144 de contexto y un prompt más detallado que el de producción. Midió 12/12 válidas al primer intento con autofix, 22 s de media y 13.6 tokens/s de mediana. Esos 12 casos son tres escenas en cuatro estilos. El N10 completo anterior produjo 13 escenas, 12 válidas a la primera y un tiempo de 2508 s con carga concurrente. [Ronda 3](../bench/twil/ronda3/resumen.md) · [Verificación N10](15-verificacion-medios.md)

```toml
[llm.role_limits.scene_author]
num_ctx = 6144
max_output_tokens = 1024

[llm.role_limits.scene_fixer]
num_ctx = 6144
max_output_tokens = 1024
```

## Comparación real

Ejecuta ambas variantes en serie en la misma máquina, con la misma versión de Ollama y los mismos pesos. Mantén constante `keep_alive` durante la comparación de contexto. Usa los mismos prompts y la misma semilla cuando el proveedor la permita. Repite con orden invertido si el objetivo es atribuir una diferencia de latencia.

```sh
git status --short
cargo build --locked -p ferimenty
salida=$(mktemp -d)
cp deploy/profiles/dev-mac.toml "$salida/control.toml"
cp "$salida/control.toml" "$salida/candidato.toml"
# Añade las dos tablas anteriores sólo a candidato.toml.
for variante in control candidato; do
  mkdir "$salida/$variante"
  python3 scripts/measure-real.py --trace "$salida/$variante/recursos.jsonl" -- \
    target/debug/ferimenty run --profile "$salida/$variante.toml" \
    --data-dir "$salida/$variante/datos" \
    --prompt 'Explica cómo un hábito diario mejora el aprendizaje, con un ejemplo y un cierre práctico.' \
    --seconds 60 --nodes 12 --force-approve \
    > "$salida/$variante/corrida.log" 2>&1 || break
  python3 scripts/verify-render.py "$salida/$variante/datos" --real --min-scenes 12 \
    > "$salida/$variante/render.json" || break
done
```

Compara tiempo total, pico del runner, memoria GPU reportada, presión de memoria y solapamiento, más escenas producidas, escenas válidas en dos intentos, tasa al primero, fallbacks y resultado del MP4. Usa el mismo corpus para las pruebas que midan TTFT y tokens/s por escena. Para atribuir a residencia el ahorro de recarga se necesita otra comparación con el mismo contexto y sólo `keep_alive` diferente. El mock verifica el contrato enviado y el caso en que se agota el nuevo tope. La comparación real queda para una ventana de máquina reservada.

## Descarga confirmada

La comprobación inicial con wiremock devolvió HTTP 200 al pedir la descarga y mantuvo el modelo en la primera respuesta de `/api/ps`. El adaptador anterior completó la operación sin consultar el endpoint. Ahora verifica que desaparezcan los modelos administrados antes de completar la etapa, con un plazo de cinco segundos. Si el modelo anterior, o una instancia del mismo modelo con otro contexto, permanece residente, se impide enviar la siguiente generación. El cambio de modelo se puede cancelar durante la espera. La descarga al cerrar la etapa permanece acotada incluso cuando el trabajo se canceló. [Modelos residentes de Ollama](https://docs.ollama.com/api/ps)

El ejecutor propaga el fallo de descarga antes de iniciar la captura. El seguimiento de residencia del adaptador cubre sus propias solicitudes. Los clientes externos que llaman directamente a Ollama quedan fuera del turno de Ferimenty. HTTP y MCP HTTP usan un `App` común. CLI y MCP stdio son composiciones distintas.

```sh
cargo test --locked -p ferimenty-config -p ferimenty-adapter-llm-ollama -p ferimenty-app -p ferimenty
```

La integración sobre la exportación de video v5 pasó formato, Clippy focal con `-D warnings` y 61 pruebas focales. Con ese binario, `scripts/e2e.sh --profile fake --bin <binario>` confirmó que HTTP y MCP coinciden en guion, estado, 20 nodos y tamaño del MP4. Queda pendiente medir las dos variantes con Ollama real.

## Turno local entre procesos

El perfil `dev-mac` usa el mismo turno de LLM y Chromium para Ferimenty.app, CLI y MCP stdio de la misma cuenta. El Launcher selecciona `dev-mac` por defecto al iniciar `serve`; `run --profile dev-mac` y `mcp-stdio --profile dev-mac` usan la misma composición. Las tres entradas apuntan a `127.0.0.1:11434` y resuelven `~/Library/Application Support/Ferimenty/heavy-turn.lock` fuera de `--data-dir`. En Unix el archivo nuevo se crea con permisos de solo lectura y escritura para el usuario (`0600`). Se abre sin truncar y debe conservarse mientras haya procesos que usen el turno. Rust libera el bloqueo al cerrar el descriptor, incluso si cae el proceso. La herramienta usa Rust 1.99.1, que incluye `File::try_lock` desde 1.89. [Bloqueo de archivos de Rust](https://doc.rust-lang.org/std/fs/struct.File.html#method.try_lock)

El guard reserva el archivo antes de consultar `/api/ps` y lo retiene durante inferencia o captura, incluida la confirmación de descarga del modelo al terminar la fase LLM. Un turno ocupado devuelve `RESOURCE_BUSY`. Si cae un proceso con un modelo cargado, la siguiente toma obtiene el bloqueo de archivo y consulta Ollama otra vez. Cualquier modelo que siga residente bloquea la toma. Consulta `ollama ps` en ese endpoint y espera el fin del trabajo externo o la expiración del modelo. Si confirmas que un modelo lo dejó exclusivamente un proceso Ferimenty que ya terminó, puedes descargar esa etiqueta con `ollama stop <modelo>`. Cuando `ollama ps` quede vacío, reintenta el trabajo con el mismo archivo de bloqueo. Los clientes externos de Ollama pueden cargar modelos al margen del turno cooperativo.

Los perfiles que omitían `resources.host_lock` conservan su semáforo local. En Linux o en contenedores se puede optar por la misma ruta absoluta en un volumen compartido. La voz conserva su control de concurrencia local y no adquiere el archivo de LLM/Chromium.

La recuperación verificada corresponde a la caída de Ferimenty durante inferencia. La cancelación normal de una captura cierra el grupo de Chromium. Si el proceso padre recibe `SIGKILL` durante una captura, el turno se libera y podría quedar un navegador huérfano. El chequeo de residencia consulta únicamente el endpoint Ollama.

```sh
cargo build --locked -p ferimenty
node scripts/tests/host-turn.mjs target/debug/ferimenty
```

El comando ejecuta dos servidores reales con datos separados y un Ollama simulado. Comprueba rechazo MCP mientras HTTP posee el turno, recuperación tras terminar abruptamente HTTP, nuevo rechazo si el daemon aún reporta un modelo y éxito de MCP tras liberar la residencia. Verifica permisos del archivo y comprueba que conserva el mismo inodo después de la recuperación.

El candidato de código `ae3e87033305e74ed48aedb3d0a793300d95cc85`, integrado sobre v6, pasó formato, Clippy focal, 65 pruebas de Rust y el recorrido de los dos procesos con Ollama simulado. N8 confirmó paridad HTTP/MCP de guion, estado, 20 nodos y tamaño de MP4, además del contrato HTTP de errores, SSE y rangos.

Queda pendiente comparar las latencias con Ollama real. Para perfilar escenas con modelo precargado se puede usar el mismo corpus de [ronda 3](../bench/twil/ronda3/resumen.md) con `run_ronda3.py --ctx 8192` y `--ctx 6144` en salidas separadas. El banco usa el mismo modelo, semilla y validador. Para medir inicio frío, llama a `Backend.chat` en el mismo banco sin la solicitud previa de calentamiento y verifica `ollama ps` vacío antes de cada variante.
