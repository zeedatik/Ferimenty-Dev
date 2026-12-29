# Contrato v15. Densidad de escenas exacta

Cambio aditivo (proceso de docs/14 §4.4). `CONTRACT_VERSION` pasa de 14 a 15 (prueba: `cargo test -p ferimenty-domain` comprueba `CONTRACT_VERSION == 15`). Continúa [CAMBIO-6](CAMBIO-6.md) (el tope `nodos_objetivo`) y la segmentación de docs/14 §2. v16 queda reservado para otro cambio. Los proyectos v4 a v14 se abren y se ejecutan igual que antes.

## Problema

El usuario elegía solo un número, `nodos_objetivo`, y el sistema lo trataba como un **máximo**: el segmentador recibía «devuelve entre N-2 y N nodos», el validador aceptaba `N-2..=N`, el mínimo estaba fijo en 8 y no había forma de pedir «una imagen cada 2 segundos». Una historia corta de 30 s con 3 imágenes o una narración visual de 60 imágenes en 10 minutos no se podían expresar, y el número final dependía de lo que el modelo quisiera devolver.

## Decisiones

- **Tres modos** al crear el proyecto (`ajustes.densidad`, etiquetado por `modo`):

| Modo | Dato | Cantidad que exige el segmentador |
| --- | --- | --- |
| `cantidad` | `nodos_objetivo` de 3 a 60 | EXACTAMENTE `nodos_objetivo` (tolerancia 0) |
| `ritmo` | `segundos` de 1,5 a 30 (la interfaz ofrece 2, 3, 4, 6, 8 y personalizado) | `N = round(duración objetivo / segundos)` limitado a 3..=60; tolerancia 0, salvo ±1 cuando duración / segundos cae exactamente en la mitad (por ejemplo 30 s a 4 s = 7,5: se aceptan 7 y 8) |
| `automatico` | ninguno | un rango: `min = round(duración / 8)` y `max = round(duración / 2,5)`, ambos entre 3 y 60. Equivale a entre una imagen cada 8 s y una cada 2,5 s. El modelo elige según la riqueza visual |

- **Compatibilidad**: `densidad` es opcional y no se escribe si falta. Un proyecto v4 a v14 la tiene vacía, conserva su `nodos_objetivo` como máximo y la tolerancia de dos beats por debajo. Un proyecto nuevo que no indica modo recibe `cantidad` (cantidad exacta), también por HTTP, CLI y MCP. En `ritmo` y `automatico` el servidor mantiene `nodos_objetivo` sincronizado (N resuelto o tope) al crear y al editar ajustes o duración, de modo que el presupuesto de imágenes de v6 sigue siendo `nodos_objetivo` y coincide con N. El rango mínimo de `nodos_objetivo` baja de 8 a 3.
- **Prompt del segmentador** (`segmentador.md`): ya no fija «un nodo cada 3-6 s». En modo exacto el mensaje trae `modo_densidad: exacto`, `nodos_objetivo: N (EXACTAMENTE N nodos; ni más ni menos)` y `palabras_por_nodo`; en modo rango trae `nodos_minimo`, `nodos_maximo` y una sugerencia central. No hay plazas libres para `visual_split` en modo exacto (los beats ya ocupan las N imágenes).
- **Validación** (`validate_segmentation_target`, `SegmentTarget`): la cantidad debe estar en `min..=max`. Además hay avisos (no errores) `beat_too_short` (menos de 4 palabras) y `beat_too_long` (más de 45, unos 17 s de voz), narración vacía sigue siendo error.
- **Si el LLM no cumple**: la etapa `segment` hace UN reintento con retroalimentación puntual («te faltan 2 beats: devolviste 6 y se piden EXACTAMENTE 8. Divide los beats con la narración más larga en el límite de una oración, sin cambiar el texto»; o «te sobran 3 beats ... Une los beats adyacentes más cortos»). Si aún no cumple, se queda con la propuesta más cercana y la **ajusta en código** (`adjust_to_target`): divide el beat de narración más larga en el límite de oración más cercano al centro (si no, coma, si no, la mitad de las palabras; nunca deja menos de 3 palabras) o une los dos beats adyacentes de menor suma de palabras (el cierre conserva su tipo `cta`; el gancho conserva `title`). Registra el aviso `segment_count_adjusted` con lo que devolvió el modelo y lo que se hizo. Si el guion no tiene palabras para llegar al número pedido, queda lo máximo posible y se avisa `segment_count_unreachable`. El respaldo `RuleSegmenter` pasa por el mismo ajuste, así que también produce la cantidad exacta.
- **El texto del guion se conserva al segmentar.** La propuesta del modelo debe cubrir las palabras del guion aprobado en orden. Los cortes aprobados toman la puntuación y las mayúsculas del original, con espacios normalizados y las anotaciones de sonido excluidas de la voz. Si hay adiciones, supresiones o cambios de orden, el modelo recibe el hallazgo. Si agota los intentos, se usa `RuleSegmenter`. El ajuste de densidad solo reparte o une esas palabras.
- **Propagación**: la etapa de escenas ya lee `planned_image_count()`, así que con N beats genera N PNG; los segundos planos (`visual_split`) solo caben en `automatico` y en proyectos heredados cuando sobran plazas. El editor v9 no cambia N al rehacer. Añadir un beat sigue exigiendo plaza libre (`image_budget`). La cabecera del proyecto muestra «12 imágenes exactas (1 cada 5 s)», «10 imágenes (1 cada 6 s)» o «automático, hasta 24 imágenes»; el detalle de la etapa de escenas, «5 de 12 PNG». La interfaz de creación muestra «≈ 12 imágenes, 1 cada 5 s» y avisa si una imagen dura menos de 1,5 s, si la voz diría menos de 4 palabras por imagen, si salen menos de 3 imágenes o si pasan de 15 s en pantalla.
- **ENT-1**: `nodos_objetivo` 3..=60 y `densidad.segundos` 1,5..=30 se validan en `validate_settings` (un solo punto, usado por HTTP, MCP y CLI); fuera de rango da 422 `out_of_range` con `path` y pista.

## Dominio, puertos, HTTP, MCP, CLI y front

| Pieza | Cambio |
| --- | --- |
| `ProjectSettings` | `densidad: Option<SceneDensity>` (`cantidad`, `ritmo{segundos}`, `automatico`), sin escribir si falta |
| `logic::density` | `segment_target`, `rhythm_nodes`, `auto_range`, `sync_nodes`, `preview`, `adjust_to_target`, `count_feedback` |
| `logic::validate` | `validate_segmentation_target`; `validate_segmentation` se conserva con la semántica heredada |
| Etapa `segment` | reintento puntual, ajuste determinista, avisos `segment_count_adjusted` y `segment_count_unreachable`; resultado con `target`, `llm_beats` y `adjusted` |
| HTTP | sin rutas nuevas: `POST /api/proyectos` y `PATCH` aceptan `ajustes.densidad` |
| MCP | `create_project`: `target_beats` pasa a 3..=60 y se añaden `rhythm_seconds` y `auto_scenes` (excluyentes; 32 herramientas, sin herramientas nuevas) |
| CLI | `ferimenty run`: `--nodes N` (exacto), `--rhythm SEGUNDOS`, `--auto-scenes` (excluyentes) |
| Front | selector «Cuántas imágenes» con los tres modos y resultado esperado (`front/js/nucleo/densidad.js`, espejo del dominio comprobado en `front/tests/contract.mjs`) |

## Verificación

Entorno de las pruebas automáticas: macOS arm64 (M1, 8 GB), Rust 1.99.1, Node 26.13.1, perfil `fake`, destino de compilación propio.

```sh
export CARGO_TARGET_DIR=$PWD/../.target-dens
cargo test -j2 --locked -p ferimenty-domain                    # modos, redondeos, bordes 3 y 60, ajuste y texto intacto
cargo test -j2 --locked -p ferimenty-app --test density        # e2e fake: cantidad 3/4/12, ritmo 2 s y 6 s, automático, reintento, ajuste, respaldo y v14
cargo test -j2 --locked -p ferimenty --test app_sqlite_fs      # CLI: --nodes y --rhythm
cargo test -j2 --locked -p ferimenty-adapter-mcp               # rangos de target_beats, rhythm_seconds y auto_scenes
node front/tests/contract.mjs                                  # espejo JS y formulario
scripts/e2e.sh --profile fake                                  # HTTP: ritmo resuelve N, 422 fuera de rango, proyecto sin modo = cantidad
```

### Qwen3-4B instruct real

Entorno: macOS arm64 (M1, 8 GB), Ollama nativo con `qwen3:4b-instruct-2507-q4_K_M`, `segmentador.md` real, `num_ctx` 8192, `num_predict` 6144, temperatura 0,3, una sola muestra por caso, historia fija de 30 s y 81 palabras (guardiana de faro). **No pasó por la aplicación**: otro proceso mantenía el modelo residente en Ollama durante toda la sesión y `ensure_idle` del adaptador (con razón) rechaza el turno si hay modelos que no son suyos, así que el intento con `ferimenty serve --profile dev-mac` falló con `RESOURCE_BUSY` y no se forzó la descarga de un modelo ajeno. En su lugar [`bench/densidad/segmentador-real.mjs`](../../bench/densidad/segmentador-real.mjs) llamó a `/api/chat` con el mismo prompt, el mismo mensaje de usuario que arma `segmenter_user` y la misma lógica de `Ctx::ask` (hasta 3 intentos si el JSON no es válido, con el error como retroalimentación) y del reintento de cantidad. El ajuste determinista no se ejecutó con el texto real del modelo (lo cubren las pruebas con el segmentador simulado).

| Caso (30 s) | Beats pedidos | Qué devolvió el modelo antes del ajuste | ¿Hizo falta el ajuste? |
| --- | --- | --- | --- |
| N = 5 | 5 | JSON inválido en el 1.er intento y válido en el 2.º con **5 beats** (10, 22, 22, 15 y 22 palabras) | No |
| N = 10 | 10 | **Sin JSON válido en 3 intentos seguidos** (comillas rotas, por ejemplo `"concept",` en lugar de `"concepto": "..."`); no llegó a entregar un número de beats | Sí: respaldo `RuleSegmenter` y ajuste a 10 (aviso `segmenter_fallback` y `segment_count_adjusted`) |
| Ritmo 3 s (30 / 3 = 10) | 10 | Igual que N = 10 (el mensaje al modelo es idéntico): 3 intentos sin JSON válido | Sí, igual |

Lectura honesta: a 10 beats en 30 s (unas 8 palabras por beat) el 4B no mantiene el JSON bien formado, así que el valor del ajuste y del respaldo es real: sin ellos el usuario habría recibido un error o, en el mejor caso, otra cantidad. El resultado a N = 5 sí confirma que, cuando el JSON sale bien, el modelo respeta la cantidad pedida en la primera respuesta. Con una muestra por caso no se puede afirmar una tasa. Salida cruda en [resultado-2026-11-25.jsonl](../../bench/densidad/resultado-2026-11-25.jsonl); para repetirla con Ollama libre: `node bench/densidad/segmentador-real.mjs crates/ferimenty-playbook/assets/prompts/segmentador.md`. Hay que repetirlo por la aplicación, con el modelo libre, y valorar si conviene un `format` con JSON Schema para el segmentador cuando N es alto.


## Pendientes

- **Dividir y unir escena en el editor** (acciones explícitas que cambian N): no se implementó; hoy N solo cambia editando los ajustes del proyecto o añadiendo y borrando beats dentro del tope. Requiere una herramienta MCP más (la lista de 32 está cerrada por prueba) y rutas en docs/14 §3.8.
- La interfaz no edita `densidad` de un proyecto ya creado (el PATCH HTTP sí).
- El modo automático no guarda la justificación del modelo; la explicación que ve el usuario es el criterio fijo de la interfaz.
- El ritmo usa la duración objetivo, no la duración real del guion; si el guion queda muy distinto el ritmo real también (la etapa de voz ya avisa del desvío de duración).
- `scripts/e2e.sh` no tiene `--rhythm` ni `--auto-scenes` (sí `--nodes`); para el perfil real se usa `ferimenty run` directamente.

## Videos breves (5 a 29 s)

`duracion_objetivo_seg` admite de 5 a 600 s (`MIN_DURATION_SEG`, `MAX_DURATION_SEG` en `logic::timeline`). Por debajo de 30 s (`BRIEF_BELOW_SEG`):

- Guion: una sola idea; no se exige protagonista con nombre, gancho largo ni arco, y la profundidad de historia no se aplica. Hasta 15 s la banda de palabras es proporcional (5 s: 11 a 17; 8 s: 17 a 27; 10 s: 21 a 33).
- Imágenes: un proyecto que no elige cantidad usa `max(3, round(duración / 3))` en lugar de 20. Una cantidad explícita se respeta. Ritmo y automático conservan sus fórmulas (mínimo 3).
- Animado: cada imagen es una escena con la entrada, el énfasis y la cámara de siempre. No hay un sistema de fases: el segmentador recibe la instrucción de separar la acción en fases, y que se cumpla depende del modelo.
- La duración final la fija el audio real; si se aleja más de 15 % del objetivo sale el aviso de siempre.

De 30 s en adelante no cambia nada.

## Ritmo del video final

- Los proyectos nuevos salen a `BASE_VIDEO_PACE` = 1,15 (`logic::timeline`; el front lo repite en `densidad.js` y una prueba lo compara). `ajustes.ritmo_video` es la velocidad elegida encima: 1 = «Normal», máximo 1,3 (~1,5 real; un 1,35 guardado antes se limita a 1,3). El ajuste 3D a la duración objetivo nunca baja ese ritmo: solo puede subirlo hasta un 8 %. CLI `run --speed`, MCP `create_project.video_speed` y `assemble_video.speed`.
- Proyectos sin el campo: ritmo original, sin marcarse obsoletos.
- Se aplica al ensamblar: `atempo` en cada voz (conserva el tono), subtítulos y cortes divididos por el factor, y la animación muestreada en `t * factor` con los fotogramas justos a 30 fps. No se regenera guion, voz ni imágenes. Se descartó acelerar el MP4 terminado porque obliga a tirar o duplicar fotogramas y recodificar.
- La duración pedida es la del video final: la banda de palabras usa `duración × factor`; la densidad de imágenes usa la duración final.
