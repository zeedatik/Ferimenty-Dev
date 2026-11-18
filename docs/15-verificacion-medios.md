# Verificación de medios reales N9 y N10

El [criterio de salida del núcleo](14-plan-construccion-nucleo.md#42-hitos-dependencias-slices-y-criterios-de-salida) pide comprobar contenedor, pistas, duración, escenas, fotogramas negros y subtítulos. Las pruebas de este documento usaron directorios de datos aislados en una MacBook Air M1 de 8 GiB con macOS 26.6.2, Brave 157.1.99.57, FFmpeg-full 9.0.2 y Ollama 0.40.16.

## Cambios en el ensamblado y la verificación

| Cambio | Efecto comprobado |
|---|---|
| `204668a` | El adaptador FFmpeg normaliza rutas a absolutas antes de ensamblar y escapa las rutas de concat y del filtro ASS. La prueba real cubre espacios, apóstrofes, dos puntos, corchetes y comas. |
| `e656d2d` | `-copyts` conserva el reloj de los clips al concatenar AAC. Antes, la prueba de tres clips ensamblaba 6.266666 s para 6.2200003 s de entrada. Después mide 6.233333 s y pasa el límite de un fotograma con ASS y en copia de pistas. |
| `8632280` | [`verify-render.py`](../scripts/verify-render.py) verifica el resultado con `ffprobe`, suma las muestras WAV, ejecuta `blackdetect` y compara tres fotogramas con una copia sin subtítulos. [`measure-real.py`](../scripts/measure-real.py) ejecuta `/usr/bin/time -lp` y registra RSS, tamaño de modelo reportado por Ollama y concurrencia con el navegador del proceso. |

Se ejecutaron `cargo fmt --all -- --check`, Clippy focal con `-D warnings`, 37 pruebas convencionales de `ferimenty`, `ferimenty-adapter-ffmpeg` y `ferimenty-render-plan`, y las 6 pruebas reales del adaptador FFmpeg.

```bash
FERIMENTY_IT_MEDIA=1 cargo test --locked -p ferimenty-adapter-ffmpeg \
  --test media -- --ignored --test-threads=1
```

## N9 con captura y ensamblado reales

```bash
cargo build --locked -p ferimenty
datos=$(mktemp -d)
target/debug/ferimenty run --profile media --data-dir "$datos" \
  --prompt 'Cómo los hábitos cotidianos hacen duradero el aprendizaje' \
  --seconds 60 --force-approve
python3 scripts/verify-render.py "$datos"
```

El perfil usó guion y voz sintéticos, captura Brave por CDP, FFmpeg con libass y persistencia SQLite/FS. El MP4 anterior al cambio de reloj excedía la suma de WAV por 48.416 ms. Tras el cambio, el proyecto `81cad9eb-5475-43b5-a584-d56ed6da399e` llegó a `ENSAMBLADO` y el verificador devolvió 0.

| Comprobación | Resultado |
|---|---|
| Escenas y formato | 20 PNG. MP4 1080×1920, H.264 y AAC a 30 fotogramas/s. |
| Duración | 78.533333 s en contenedor y ambas pistas. Los WAV suman 78.518250 s. Diferencia de 15.083 ms frente al límite de 33.333 ms. |
| Intervalos negros | Cero con `blackdetect=d=0`. |
| Subtítulos quemados | Coincidencias de 24 466, 22 152 y 13 740 píxeles sobre las máscaras de glifos a 13.100, 39.345 y 65.400 s. El MP4 tiene pistas de audio y video. |
| Evidencia | `media-fixed-run.log`, `media-fixed-render.json` y `renders/video_v1.mp4`. SHA-256 `c026c9da53cf8d9d7b70adcc5ad719e666aafa121a1839a39611a1754828f836`. |

La corrida tomó 314.62 s con otros procesos activos en la máquina. El perfil apuntaba a 60 s y avisó que la voz sintética duraba unos 79 s. La tolerancia de aceptación se calcula contra la suma de WAV.

## N10 con Ollama y voz real

```bash
cargo build --locked -p ferimenty
datos=$(mktemp -d)
python3 scripts/measure-real.py --trace "$datos/resource-samples.jsonl" -- \
  target/debug/ferimenty run --profile dev-mac --data-dir "$datos" \
  --prompt 'Explica en español cómo los hábitos cotidianos hacen duradero el aprendizaje. Usa un ejemplo concreto y cierra con una acción sencilla.' \
  --seconds 60 --nodes 12 --force-approve
python3 scripts/verify-render.py "$datos" --real --min-scenes 12
```

La corrida usa el Qwen `qwen3:4b-instruct-2507-q4_K_M` en Ollama, TTS de macOS con `say` y `afconvert`, Brave, y FFmpeg-full. El proyecto `0677da4d-682d-4bf1-a6ec-2ce40f22057d` registró score 10 con umbral 8. Se pasó `--force-approve` para que la comprobación llegara hasta medios aun con un score inferior. El score obtenido permite la aprobación automática. Segmentación válida al tercer intento y 13 escenas frente a 12 solicitadas. Las dos respuestas previas terminaron con HTTP 200 y sin truncado. Se observó rechazo de salida en el ejecutor, pero el detalle de parseo o validación no quedó en la traza. El audio real midió unos 87 s y generó el aviso previsto de desviación del objetivo.

La CLI terminó con código 0 en 2508.39 s. N9 fija un mínimo de 15 escenas y el comando de N10 solicita 12 con tolerancia de segmentación de ±2. La verificación de N10 usa `--min-scenes 12` y reporta la cantidad observada.

| Comprobación | Resultado |
|---|---|
| Escenas válidas | 12 de 13 al primer intento, `scene_first_try_rate` 92.31 %. Una escena `b12` usó plantilla de respaldo después de tres intentos por `schema /cast/0`. Se supera el mínimo de 90 % en dos intentos. |
| MP4 | H.264/AAC a 1080×1920 y 30 fotogramas/s. Contenedor y ambas pistas de 87.400000 s frente a 87.415792 s de WAV. Diferencia de 15.792 ms frente al límite de 33.333 ms. |
| Imagen y subtítulos | Cero intervalos negros con `blackdetect=d=0`. 16 397, 6711 y 12 471 píxeles cambiados sobre las máscaras de glifos a 14.770, 44.080 y 74.385 s. |
| Concurrencia | En 4355 muestras por descendencia y grupo de procesos se registraron 49 muestras con Brave de Ferimenty y cero con ese Brave y `llama-server` a la vez. Hubo 236 muestras de `llama-server` junto a Brave externo de las pruebas N6/N9. El monitor preliminar clasificaba todos los navegadores headless juntos y tuvo 321 muestras sin respuesta de `/api/ps`. El cálculo del proceso residente usa la traza de grupos del sistema. |
| Memoria | `/usr/bin/time -lp` reportó 765 673 472 bytes RSS máximo y 20 399 296 bytes de huella máxima. Picos muestreados de 3 110 048 KiB RSS para `llama-server` y 656 576 KiB para el grupo Brave. Ollama reportó hasta 3 233 074 380 bytes de memoria GPU del modelo. Memoria libre del sistema observada de 12 % a 64 %. |
| Evidencia | `real-run.log`, `real-run.json`, `real-processes-by-group.jsonl`, `real-memory-pressure.log` y `real-render.json`. SHA-256 del MP4 `eb64f8a257840656642c083db8fd7be25a0e0c36ac7e63d02365bdc7cbb3437f`. |



### Revisión visual de los PNG archivados

Se revisaron los PNG originales del proyecto N10 y los campos `cast`, `props` y `warnings` de sus escenas en SQLite.

| PNG | Cast / props | Imagen y validación |
|---|---:|---|
| `png/s10.png` | 0 / 0 | «ESTUDIAR NO BASTA», título sobre fondo. `title-infographic` emitió `template_mismatch` porque espera 1–2 personajes. |
| `png/s11.png` | 0 / 0 | Tarjeta `quote-card` con comillas decorativas. El título «REPELE DIARIO PARA RECORDAR» requiere revisión editorial. La plantilla admite cero personajes. |
| `png/s13.png` | 0 / 0 | «APRENDIZAJE EN RUTINA», título sobre fondo. `title-infographic` emitió el mismo `template_mismatch`. |

La comprobación de fotogramas negros y el 92.31 % de escenas válidas permiten que el pipeline llegue al MP4. Las dos escenas con advertencia carecen de la ilustración que pide su plantilla.

### Segundo ensamblado por MCP con Ollama como cliente

El 18 de noviembre se inició el binario integrado v3 con `ferimenty mcp-stdio --profile dev-mac --data-dir <copia-N10>`. Un cliente local leyó el esquema de `assemble_video` mediante `tools/list` y lo pasó como función a `POST /api/chat` de Ollama. Se usó `qwen3:4b-instruct-2507-q4_K_M`, `think=false` y `keep_alive=0`. El cliente descargó el modelo antes de ejecutar la llamada MCP emitida por Ollama.

```json
{"name":"assemble_video","arguments":{"project_id":"0677da4d-682d-4bf1-a6ec-2ce40f22057d","subtitles":"karaoke"}}
```

`get_job` devolvió `succeeded` para `619e7ec0-8595-4848-a188-c50ecaab0e21`. `resources/read` en `ferimenty://projects/0677da4d-682d-4bf1-a6ec-2ce40f22057d/video` devolvió `renders/video_v2.mp4`. `python3 scripts/verify-render.py <copia-N10> --real --min-scenes 12` pasó. Las versiones v1 y v2 tienen el mismo SHA-256. `mcp-real-rpc.jsonl`, `mcp-real-summary.json` y `mcp-real-render.json` contienen las llamadas, el recurso devuelto y las comprobaciones. Este ensayo vuelve a ensamblar a partir de la voz y las escenas de N10; queda pendiente la reautoría completa del guion y las escenas con las herramientas de MCP.



### Proyecto nuevo conducido por Ollama vía MCP

```sh
scripts/e2e.sh --profile real --mcp --seconds 60 --nodes 12 --force-approve
```

Ollama recibe los esquemas MCP de `create_project` y `run_all` y emite ambas llamadas. El cliente comprueba cada nombre y argumento. Antes de enviar `run_all`, confirma que Ollama descargó el modelo cliente. Ferimenty produce guion, beats, voz, escenas y MP4 con los adaptadores de `dev-mac`. El cliente obtiene el estado y el recurso de video mediante MCP. El verificador mide el MP4 y la calidad de escena del motor integrado. La medición registra memoria y solape entre Ollama y Chromium, incluido Chromium cuando Ferimenty es subproceso del cliente Node.

La corrida acotada de control real usa los mínimos de proyecto y se registra por separado de la corrida de 12 escenas:

```sh
scripts/e2e.sh --profile real --mcp --seconds 30 --nodes 8 --force-approve
```

El seguimiento del trabajo tiene un límite de 60 minutos. Si se agota, el cliente solicita su cancelación. Se conservan `run.log` con las dos llamadas y los identificadores MCP, `resource-samples.jsonl`, `verification.json` si se llega a verificar y los archivos del proyecto. La prueba reproduce el control del ciclo completo con el motor integrado. La autoría externa del guion y las escenas mediante `write_script`, `define_beats` y `submit_scene_spec` solo se comprobó con fakes; sigue pendiente con un cliente real.

La preparación del smoke se verifica con Ollama simulado y el pipeline fake. El mock exige `keep_alive: 0`, simula la descarga tras una primera observación de residencia y verifica que el cliente llega a `ENSAMBLADO` con un proyecto nuevo de ocho nodos.

```sh
cargo build --locked -p ferimenty
node --test scripts/tests/mcp-ollama.mjs
```

Al preparar esta prueba aún no se había ejecutado desde proyecto nuevo con Ollama real. La referencia de 13 escenas por CLI tomó 2508.39 s con procesos concurrentes. Para el primer ensayo MCP real se reserva la Mac sin Docker, compilaciones ni otras corridas para poder interpretar la memoria y el solape.

## Recursos y adaptadores que condicionan el empaquetado

| Componente | Entorno verificado | Implicación de distribución |
|---|---|---|
| Núcleo Rust | CLI `run` sobre SQLite, sistema de archivos y `SemaphoreGate` de un hueco. | Volumen persistente para `ferimenty.db` y `data/proyectos`. HTTP local tiene puerto 8787 por defecto, con front, API, SSE y medios. MCP stdio usa stdin/stdout. La opción MCP HTTP comparte el listener local con token. |
| LLM | Ollama nativo en `127.0.0.1:11434`, inferencia Qwen vía llama.cpp y tamaño de modelo de 3.23 GB reportado por el runtime con contexto 8192. | En un VPS sin GPU, los pesos, la caché de contexto y las inferencias usan RAM del host. Ollama CPU, Chromium y FFmpeg compiten por RAM y núcleos. En Linux con GPU discreta, medir presupuesto de VRAM y RAM por separado. [Ollama en Docker](https://github.com/ollama/ollama/blob/main/docs/docker.mdx) · [GPU en Docker Compose](https://docs.docker.com/compose/how-tos/gpu-support/) |
| TTS | `say` y `afconvert`, más prueba del contrato HTTP en el repositorio. | macOS usa los procesos del sistema. Linux requiere implementar el servicio de voz de [`tools/tts-sidecar`](../tools/tts-sidecar/README.md), con `POST /synthesize` y `GET /voices` en su red privada. |
| Captura | Brave headless por CDP, un proceso de navegador por captura. | Imagen Linux necesita Chromium fijado y fuentes instaladas. Mantener navegador y `llama-server` en fases separadas para limitar el pico. |
| Ensamblado | FFmpeg con libass, H.264 via `libx264` y AAC. | El encode probado usa CPU. Un perfil macOS con VideoToolbox requiere su propia comprobación de resultados, duración y subtítulos. |

Apple Silicon comparte la memoria del sistema entre CPU y GPU. La memoria atribuida por Ollama al modelo y el RSS muestreado pueden solaparse y no se deben sumar como presupuestos independientes. Medir presión de memoria global, procesos y modelo residente permite interpretar la Mac de 8 GiB. La VM Linux de Docker Desktop y el Ollama nativo de macOS son configuraciones distintas. [Modelo de memoria de las GPU de Apple](https://developer.apple.com/documentation/metal/choosing-a-resource-storage-mode-for-apple-gpus) · [GPU passthrough de Docker Desktop](https://docs.docker.com/desktop/features/gpu/)
