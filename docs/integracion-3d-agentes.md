# Ferimenty 3D · Guía de integración para el siguiente agente

Para música propia, efectos, tramos sin voz, animación sincronizada con un sonido, traducción de un proyecto 3D o registro de un MP4 terminado, consulta [Idiomas, portadas, videos importados y montajes propios](integracion-variantes-portadas-y-montajes.md).

## Próxima compilación de Ferimenty

Actualizado el 28 de diciembre de 2026.

**Actualización del 28 de diciembre.** La versión instalada ya incorporó stride y street.detail y se validó por MCP. La mejora de objetos y lectura por lotes de esta revisión está en fuentes y pendiente de empaquetar. Compila núcleo y motor desde el mismo árbol. Incluye [props_3d.rs](../crates/ferimenty-scene/src/props_3d.rs), los módulos de dirección, acciones, biblioteca y encuadre, [la guía que se incrusta en MCP](biblioteca-3d.md) y [el esquema](../tools/ferimenty-3d/story.schema.json). Los nuevos gestos se convierten en claves v2 antes del encuadre.

En la app compilada, comprueba con [la entrega de regalo](../tools/ferimenty-3d/examples/biblioteca/entrega.json) que aparecen hold, give y pour en el catálogo. Envía la escena con submit_scene_3d, revisa warnings, previsualiza y compara el contacto con [la muestra](../pruebas/direccion-objetos/entrega.jpg). Los planes plan_scene_* son opcionales. Usa approve_scenes_3d con los tokens vigentes. [Estado y límites de rendimiento](estado-3d-y-tiempos.md).

Al compilar conserva [regalo-vivo.json](../tools/ferimenty-3d/examples/biblioteca/regalo-vivo.json). El MCP lo incluye en tiempo de compilación. Comprueba ferimenty://playbook/3d y ferimenty://playbook/3d-v3 tras reiniciar el cliente. Verifica timeline en la respuesta por lote, los avisos de entradas tardías y la continuidad de los nodos con reuse. [Diagnóstico y límites](estado-3d-y-tiempos.md).

Conserva [direccion-agentes-3d.md](direccion-agentes-3d.md) al compilar. El MCP lo incrusta con `include_str!`. Tras reiniciar el cliente, verifica que `ferimenty://playbook/3d` contenga «Dirección libre según la intención». La modalidad v2 permite dirigir el entorno por sí solo. La alternativa de dos personajes se documenta en `ferimenty://playbook/3d-v3`. Si cambias las instrucciones, mantén alineados get_video_options, get_illustration_tasks, las descripciones de herramientas y la respuesta de vista previa. Los ejemplos ilustran sintaxis y las decisiones artísticas corresponden al agente según el encargo.

Verifica la auditoría con dos casos independientes. Un conjunto animado desde el nodo padre debe contar como movimiento de un objeto hijo. Un desplazamiento de cámara con el personaje quieto debe conservar el aviso si el plan pide una acción de ese personaje. Estos avisos orientan la revisión y nunca certifican por sí mismos el significado de la escena. [Comandos y resultados](continuidad.md#dirección-libre-para-agentes-3d--2026-12-28).

### Montaje RGB y edición parcial

Compila juntos el motor Rust, el núcleo, el plan de render, FFmpeg y el servidor MCP. Incluye el nuevo módulo `crates/ferimenty-app/src/scene3d_patch.rs` y la guía de dirección incrustada. Conserva una distribución de FFmpeg con libass. En la app empaquetada verifica lo siguiente.

1. Comprueba que `submit_scene_3d` devuelve `revision` al guardar y que `list_scenes` la muestra en `three_d`. Conserva en el proyecto los tres archivos de cada escena en `assets/3d/`, el JSON compilado, `<beat>.authored.json` con el original y `<beat>.source.json` con la revisión. Los proyectos antiguos pueden seguir con entregas completas. Se necesita guardar una vez el original para editarlo parcialmente.
2. [Prueba un cambio](direccion-agentes-3d.md#corregir-un-detalle-sin-reenviar-la-escena) con `dry_run`, después guárdalo, comprueba que se rechaza repetir la revisión anterior, previsualiza y aprueba otra vez. La revisión de edición y el token de aprobación son distintos. La revisión comprueba original, compilado, proyecto, escena y narración. Mantén los controles de vigencia de la biblioteca y la voz.
3. Usa `build_rgb_plan` en precálculo y en el montaje con entrada RGB. Conserva `RenderPlan.clip_ass` al pasar el plan al adaptador. Vacío significa montaje convencional. Si hay pistas locales, hay una entrada por clip y las cadenas vacías representan clips sin texto. La clave de caché incluye el contenido ASS local cuando lo hay. Mantén el ASS global para el informe.
4. Exporta una muestra con texto, voz y marca, también mezclando 3D y otras tomas. Verifica `video_stream_copy`, `clips_reused`, duración y sincronía en los cortes. Comprueba que al editar una palabra solo se invalida su clip si no cambian los demás tiempos ni recursos. Contrasta el resultado con una exportación sin texto. En 2D convencional conserva `build_plan`.
5. Comprueba con una cámara en movimiento que el entorno se mantiene y que una pieza hija acompaña a su padre animado. La optimización de geometría es interna al motor y mantiene el formato v2. [Pruebas realizadas y pendientes](continuidad.md#codificación-por-clip-geometría-y-edición-parcial--2026-12-28).

## Caché y clips en segundo plano

Compila desde el mismo árbol. Incluye los archivos nuevos [scene3d_cache.rs](../crates/ferimenty-app/src/scene3d_cache.rs) y [scene3d_progressive.rs](../crates/ferimenty-app/src/scene3d_progressive.rs) junto con core.rs, scene3d.rs, scene3d_submit.rs, stages/assemble.rs, ferimenty-ports/src/out.rs, el capturador Chromium, el adaptador FFmpeg y las herramientas MCP. No hace falta cambiar el formato que escriben los agentes.

1. Reinicia el servidor MCP empaquetado. Pide dos veces el mismo lote con el mismo tamaño. Comprueba que `preview_cache_hit` pase de falso a verdadero y que se conserven los fotogramas y la revisión. Modifica una escena y comprueba que solo se recapture la afectada. Un token anterior debe fallar al aprobar la escena cambiada. También se consideran la voz, el tamaño, el suavizado y la identidad del motor.
2. En un proyecto con voz completa aprueba una tanda con `approve_scenes_3d`. El campo `background_queued` cuenta entradas nuevas. Deja que el agente continúe creando. No es necesario esperar al trabajador ni pedir el montaje de cada escena. Verifica que no se publique un MP4 ni se gaste cupo en esa fase.
3. La caché de clips vive en `renders/.clips`. Ambas rutas comparten la entrada del beat, el ritmo, el redondeo acumulado, la clave y el codificador. La versión de la clave 3D cambia en esta entrega. Los clips anteriores se recalculan al necesitarlos. El modo RGB24 prepara el formato del proyecto. Otros formatos o un cambio de ritmo pueden exigir nuevos clips. Conserva el marcador de inmovilidad junto al clip si aparece.
4. Comprueba el recuento de `clips_reused` al ensamblar y compara el resultado con un montaje en frío. La cola es opcional. La salida final sigue pasando por las revisiones, el control de cupo y la composición habitual. Comprueba también la convivencia de la app y el MCP en procesos separados. La interrupción prioritaria opera dentro de una instancia y los procesos independientes conservan el bloqueo de recursos del equipo.

[Resultados y límites](estado-3d-y-tiempos.md#vistas-previas-y-renderizado-progresivo).

### Imagen del editor y rendimiento por lote

Compila juntos [motor](../tools/ferimenty-3d/src/main.rs), [puerto](../crates/ferimenty-ports/src/out.rs), [capturador](../crates/ferimenty-adapter-capture-chromium/src/lib.rs), [adaptador RGB](../crates/ferimenty-adapter-capture-chromium/src/motion.rs) y [generador del PNG](../crates/ferimenty-app/src/scene3d_poster.rs). El comando `poster - ANCHO ALTO FPS 3` produce exactamente un cuadro RGB24, índice 1 de una línea temporal de tres. Conserva los tiempos originales con fonemas, la cámara y el suavizado. No sustituir por `rgb24` con un solo cuadro, que tomaría el inicio.

El capturador comprueba esta capacidad con 16 × 16 al primer uso y recuerda el resultado por instancia. Si el motor carece de ella, se mantiene la ruta RGB de tres cuadros o JPEG según la configuración. El modo nuevo solo se usa para la imagen del editor. Para comprobar el paquete con el motor instalado ejecuta `python3 pruebas/rendimiento-editor-3d/compara.py "$engine"` en macOS con la variable engine apuntando al binario.

Conserva juntos scene3d.rs, scene3d_design.rs, scene3d_submit.rs y scene3d_gate.rs. Las huellas de los diseños viven solo durante la consulta actual. Después de editar un modelo, comprueba que las escenas entregadas con la versión anterior pidan revisión y que las actualizadas sigan vigentes. [Resultados y límites](estado-3d-y-tiempos.md#imagen-del-editor-y-comprobación-de-escenas-compartidas).

### Cambios que deben viajar juntos

Antes de trasladar el trabajo a otra rama o máquina, revisa `git status --short --untracked-files=all`. Hay fuentes sin seguimiento. Un parche obtenido solo con `git diff` dejaría fuera parte del motor. Conserva los manifiestos, ambos Cargo.lock, los módulos compartidos, esquemas, recursos y ejemplos usados por las pruebas. Excluye de la distribución las bases de datos, voces, tokens y proyectos de prueba.

| Componente | Qué comprobar |
|---|---|
| [Compilador v2](../crates/ferimenty-scene/src/direction_3d.rs) y [catálogo](../crates/ferimenty-scene/src/models_3d.json) | Mantener reuse, anatomías, acciones, direct.cuts, focus, offset, purpose, garden y street. El motor incluye el compilador por ruta desde [main.rs](../tools/ferimenty-3d/src/main.rs). |
| [Motor](../tools/ferimenty-3d/src/performance.rs), [apoyos](../tools/ferimenty-3d/src/performance/support.rs), [lector](../tools/ferimenty-3d/src/story.rs) y [esquema](../tools/ferimenty-3d/story.schema.json) | El lector debe aceptar focus y purpose en shots y stride en pistas custom. Conservar los contratos previos de escenas v1, v2 y de historias v3. |
| [Aplicación](../crates/ferimenty-app/src/scene3d.rs), [auditoría](../crates/ferimenty-app/src/scene3d_audit.rs) y [encuadre](../crates/ferimenty-app/src/scene3d_staging.rs) | Resolver palabras tras la voz, compilar acciones antes de centrar la cámara, conservar las revisiones y el informe shot_review con framing. Mantener la [salida RGB24 por clip](relevo-3d-1080p.md). |
| MCP integrado en ferimenty | Incluir [resources.rs](../crates/ferimenty-adapter-mcp/src/resources.rs), [schema.rs](../crates/ferimenty-adapter-mcp/src/schema.rs) y [tools.rs](../crates/ferimenty-adapter-mcp/src/tools.rs). El agente recibe el flujo actualizado por ferimenty://playbook/3d y get_illustration_tasks. |

### Construcción y prueba del paquete Mac arm64

Ejecuta en Bash desde la raíz. El [empaquetador](../deploy/macos/build-app.sh) compila ambos binarios en release, copia el front, el perfil y las licencias. Usa un destino nuevo. Omitir --bin y --engine-3d evita reutilizar ejecutables anteriores. Quita la anulación de desarrollo para comprobar el descubrimiento automático en Contents/Resources.

```bash
set -euo pipefail
unset FERIMENTY_3D_BIN
TAG="$(date +%Y%m%d-%H%M%S)"
APP="$PWD/releases/Mac/Ferimenty-$TAG/Ferimenty.app"
QA="$PWD/pruebas/paquete-3d-$TAG"
mkdir -p "$QA"
cargo test --locked -p ferimenty-app -p ferimenty-scene -p ferimenty-adapter-mcp --lib
cargo test --locked -p ferimenty --test scene3d
cargo test --release --locked --manifest-path tools/ferimenty-3d/Cargo.toml
bash deploy/macos/build-app.sh --out "$APP"
bash deploy/macos/smoke-app.sh "$APP" 2>&1 | tee "$QA/smoke.log"
R="$APP/Contents/Resources"
test -x "$R/ferimenty" && test -x "$R/ferimenty-3d"
test -d "$R/licencias-3d"
"$R/ferimenty" version
shasum -a 256 "$R/ferimenty" "$R/ferimenty-3d" > "$QA/binarios.txt"
SRC="$PWD/pruebas/paso-criatura/paso.json"
"$R/ferimenty-3d" check < "$SRC"
"$R/ferimenty-3d" video "$QA/paso.mp4" 576 384 24 48 < "$SRC"
ffprobe -v error -show_entries stream=width,height,nb_frames,duration "$QA/paso.mp4"
```

El [JSON de prueba](../pruebas/paso-criatura/paso.json) debe estar disponible en el equipo de compilación. El resultado esperado es una toma muda de 2 s y 48 cuadros. Compara con [los seis cuadros de referencia](../pruebas/paso-criatura/paso.jpg). Deben alternarse los tenis, doblarse las rodillas y verse faroles, jardineras y acera. Con detail activo cada fachada consume 36 nodos en vez de 24, con un límite de 192 por escena. [Parámetros de stride y alcance](descubrimiento-3d.md#criaturas-bípedas-y-detalle-de-calle).

### Verificación desde el MCP empaquetado

1. En un cliente de prueba lanza `"$R/ferimenty" mcp --profile media-voz --data-dir "$QA/data"` por stdio con un perfil que disponga del motor y del cupo correspondiente. Comprueba que el cliente apunta al binario recién compilado y que el perfil usa engine_3d automático. Reinicia el servidor y actualiza el catálogo de herramientas y recursos. Confirma que el playbook anuncia stride y detail=true.
2. En un proyecto 3D aislado prepara un beat y memoria. Usa Fresa como identificador de la criatura del JSON. Pasa el contenido de paso.json como document a submit_scene_3d. Comprueba primero dry_run y después la entrega real. Abre preview_scene_3d y revisa las suelas y el fondo. Aprueba con approve_scenes_3d(project_id, approvals=[{scene_id, review_token}]) solo si la toma es correcta, sin reenviar el documento. Revisa list_scenes con audit=true. Si cambian el texto, la voz o la escena, repite la revisión.
3. Para probar cortes por palabra usa [El helado fugitivo](../pruebas/descubrimiento/README.md) con la voz generada antes de entregar los cortes. El script comprobar_paquete.py de ese ensayo tiene una ruta fija al paquete anterior y usa su propio proyecto. Si lo reutilizas, apunta B a los Resources nuevos y trabaja con una copia aislada de los datos. Comprueba la mirada, el objeto revelado y la reacción en el video cuando sampled sea falso. El indicador framing no detecta oclusiones.
4. Para la prueba de exportación registra el formato solicitado, la duración real, la presencia de voz y subtítulos y los avisos. Verifica que el narrador no anime bocas y que el diálogo solo afecte al hablante. Comprueba también un proyecto 2D existente. El ensamblado consume cuota. Guarda resultados y pendientes por plataforma en [continuidad](continuidad.md).

Si falla el reconocimiento de stride o purpose, compara primero las rutas y hashes de los dos ejecutables. Si el video del motor funciona pero el agente desconoce los campos, revisa el servidor MCP que está activo. Windows requiere su propio motor nativo y Web un backend capaz de ejecutarlo. Mantén sus entregas en releases/Windows y releases/Web.

## Referencias y antecedentes

[Movimiento natural, anticipación y entorno · Ensayo de Rayo](movimiento-natural-3d.md)

[Encuadre, desplazamiento y contacto en 3D](puesta-escena-3d.md) · [Ensayo autónomo de Rayo](../pruebas/agente-escena/README.md)

[Dirección 3D por palabra, continuidad, revisión MCP y piloto de la palanca](direccion-palanca.md)

[Actuación facial v2 y diálogo](direccion-3d.md#actuación-de-rostro-y-diálogo-en-v2) · [Pruebas de Nico y Lía](../pruebas/3d-actuacion/README.md)

[Próxima compilación 3D en Mac y conexión de RGB24 con el ensamblador](relevo-3d-1080p.md)

[Dirección por escena, anatomía de bloques y revisión de movimiento](direccion-3d.md) · [Video de la gallina](../releases/Mac/Ferimenty-Gallina-v2.mp4)


Leer primero [continuidad](continuidad.md) y el [índice](README.md). El [manual del motor](motor-3d.md) contiene los contratos completos. Conservar los cambios locales, incluidos los archivos sin seguimiento de `tools/ferimenty-3d/`. Evitar limpiezas globales del árbol.

## Punto de partida

El objetivo es convertir un guion en una historia animada coherente, con reparto y lugares persistentes, mediante JSON declarativo. Rust controla geometría, poses, contactos y render. El modelo aporta dirección artística. Mantener las mejoras reutilizables para historias futuras y los dos perfiles de generación.

- [Video de referencia del avance](../releases/Mac/Ferimenty-3D-avenida.mp4) de 6,73 s a 1280 × 720 y 30 fps. Muestra diálogo y una malla que rebota contra un brazo. [Comparación de contacto](../pruebas/3d-avenida/comparativa.jpg) y [visemas](../pruebas/3d-avenida/boca.jpg).
- [Código guardado durante la pausa](../pruebas/3d-avenida/avance-fuentes.tar.gz). Es un respaldo parcial. Trabajar sobre el repositorio actual.
- El lector de fonemas ya compila y su prueba pasa. El binario de núcleo guardado en releases es anterior a la integración. [Registro del fallo anterior](../pruebas/3d-avenida/core-final.log), resuelto.
- La prueba de voz usó marcas IPA aproximadas anotadas a mano con ayuda del espectro. En una frase la estimación automática pasó de 36 a 63 coincidencias en 117 muestras activas. [Medición](../pruebas/3d-avenida/score.json). No hay validación general de precisión fonética ni de paridad con la muestra original.

## Cómo llega un beat al video

1. **Entrada y selección.** En [assemble.rs](../crates/ferimenty-app/src/stages/assemble.rs), `prepare_motion` entra por `RenderEngine::AnimatedHtml`. Calcula fotogramas con `snap_frames` según audio y fps. Omite beats sin escena, con división activa o que superan `motion_max_frames`. Conservar los recursos 2D que usa el editor.
2. **Prioridad.** Con soporte 3D, `assets/3d/<beat.id>.json` dentro del proyecto gana sobre la generación automática. El ID real del beat es distinto del índice `shot`, que empieza en cero. El archivo explícito debe traer su propia actuación y voz. Una modificación manual de una toma no actualiza el diseño de las demás.
3. **Generación automática.** Requiere dos personajes con nombres distintos y hasta 128 beats. `script_3d` conserva el guion completo. [design_3d.rs](../crates/ferimenty-app/src/design_3d.rs) enriquece el diseño compartido, aplica fichas de `assets/3d/cast.json` y guarda diseños en `assets/3d/designs/`. Para cada toma se clona el documento, se asigna `shot` y se añaden efectos y articulación. Sin documento 3D se conserva el flujo HTML.
4. **Voz.** `dialogue_speaker` identifica al hablante. [articulation.rs](../crates/ferimenty-render-plan/src/articulation.rs) obtiene una curva a 40 Hz del WAV y las palabras. [acting.rs](../tools/ferimenty-3d/src/script/acting.rs) la convierte en movimiento facial. La narración conserva la acción y suprime la articulación. Nunca inferir que el actor de una acción es necesariamente quien habla.
5. **Captura.** [Puerto de movimiento](../crates/ferimenty-ports/src/out.rs) y [adaptador](../crates/ferimenty-adapter-capture-chromium/src/motion.rs). Cuando hay `scene_3d`, `capture_3d` inicia el ejecutable externo con `frames DIR WIDTH HEIGHT FPS COUNT`, manda JSON por stdin y comprueba los JPEG desde `f00001.jpg`. La rama 3D evita abrir Chromium. Conservar cancelación, tiempos límite y reporte de progreso.
6. **Ensamble.** El [adaptador FFmpeg](../crates/ferimenty-adapter-ffmpeg/src/lib.rs) usa los cuadros, el audio y la edición del proyecto. La CLI independiente `video` genera imagen muda. Evitar codificar un MP4 intermedio al integrar con la app. Si cambia el resultado visual para un JSON idéntico, revisar la versión de `motion_tag` en assemble.rs, actualmente `3-avenue9`.

## Qué modificar según el trabajo

| Área | Entradas principales |
| --- | --- |
| CLI externa y validación | [main.rs](../tools/ferimenty-3d/src/main.rs), [scene.rs](../tools/ferimenty-3d/src/scene.rs), [v2](../tools/ferimenty-3d/story.schema.json), [v3](../tools/ferimenty-3d/script.schema.json) |
| Guion, actuación y continuidad | [script.rs](../tools/ferimenty-3d/src/script.rs), [rig.rs](../tools/ferimenty-3d/src/script/rig.rs), [cinema.rs](../tools/ferimenty-3d/src/script/cinema.rs) |
| Escenarios y reparto | [design.rs](../tools/ferimenty-3d/src/design.rs), [avenue.rs](../tools/ferimenty-3d/src/script/avenue.rs), [esquema compartido](../crates/ferimenty-playbook/assets/schemas/diseno_3d.schema.json), [instrucciones al LLM](../crates/ferimenty-playbook/assets/prompts/diseno_3d.md) |
| Colisiones y render | [mesh.rs](../tools/ferimenty-3d/src/mesh.rs), [physics.rs](../tools/ferimenty-3d/src/story/physics.rs), [render.rs](../tools/ferimenty-3d/src/render.rs), [lighting.rs](../tools/ferimenty-3d/src/lighting.rs), [surface.rs](../tools/ferimenty-3d/src/surface.rs) |
| Código compartido con el núcleo | [compact_3d.rs](../crates/ferimenty-scene/src/compact_3d.rs), [phones_3d.rs](../crates/ferimenty-scene/src/phones_3d.rs). La CLI los incorpora por ruta relativa. Compilar desde el repositorio completo. |

Para ampliar el contrato, actualizar juntos esquema, prompt, validación Rust, ejemplos y pruebas. El JSON completo tiene límite de 64 KiB. El modelo puede añadir 24 piezas por actor y 64 por decorado. `landmark=towers` genera la avenida sin enumerar cada ventana. Para humanos orgánicos, usar `anatomy.kind=human`, `head=ball` y `body=ball`.

**Alcance físico.** En v2 las mallas trasladadas interactúan con esferas. En v3 se muestrea el esqueleto y la malla se aparta o rebota. El actor conserva la animación dirigida. Siguen pendientes la respuesta recíproca de las articulaciones, el giro y los contactos generales malla contra malla. Ver [avenue.json](../tools/ferimenty-3d/examples/avenue.json).

## Integración en la app

**Motor.** `[capture] engine_3d` en el perfil: `"auto"` (o ausente) busca `ferimenty-3d` (`.exe` en Windows) junto al ejecutable; `"off"` lo desactiva; una ruta absoluta usa ese archivo. Se resuelve en [compose.rs](../crates/ferimenty/src/compose.rs) y debe ser un archivo ejecutable. `FERIMENTY_3D_BIN` queda como anulación de desarrollo (también sobre `off`) y no concede cupo. `deploy/macos/build-app.sh` compila el motor (o acepta `--engine-3d RUTA`), verifica arm64 y lo instala en `Resources` con `licencias-3d`; `smoke-app.sh` lo comprueba.

**Entrega por MCP.** La lógica está en [scene3d.rs](../crates/ferimenty-app/src/scene3d.rs); el adaptador MCP solo la expone.

| Herramienta | Uso |
| --- | --- |
| `submit_story_3d` | Diseño v3 para una historia de dos personajes. La app arma reparto y beats, valida y prueba cada toma con `check`. Guarda `assets/3d/story.json`. |
| `submit_scene_3d` | Documento v2 o v1 de una escena (`scene_id`, `document`) o varias (`scenes=[{scene_id, document}]`, hasta 60) en `assets/3d/<beat>.json`. En lote devuelve todos los errores por escena y guarda las correctas. Manda sobre la historia. `remove=true` lo quita. |
| `design_3d` | Modelos y escenarios propios (`assets/3d/models`, `sets`), en lote, con hoja de revisión y avisos en la misma respuesta. No toca el proyecto. |
| `preview_scene_3d` | Una escena (`scene_id`) o hasta 12 (`scene_ids`), con una hoja y un `review_token` por escena. |
| `approve_scenes_3d` | Aprueba con los tokens de la vista previa vigente, sin reenviar documentos. |
| `assemble_video` | Antes de lanzar el trabajo devuelve juntos todos los faltantes. `use_3d=false` ensambla en 2D y conserva los documentos (exige las imágenes 2D). |
| `get_job` | `wait_seconds` (hasta 50) responde en cuanto el trabajo termina o falla. |

`get_video_options` informa en `readiness.three_d` la disponibilidad, el motivo, el límite, lo usado y la hora de reinicio. La guía para la IA es el recurso `ferimenty://playbook/3d`. `list_scenes` indica qué escenas tienen 3D y si quedaron desfasadas. Solo aplica a `animated_html`. Un proyecto con `animation=3d` no usa respaldo 2D: con voz y 3D en todas las frases se ensambla desde `AUDIO_LISTO`, la app crea la imagen del editor desde el propio 3D (al entregar, al aprobar o al ensamblar) y `run_stage scenes` y `run_all` no llaman al modelo para dibujar. Si cambian el guion, el reparto o el número de frases, la historia deja de usarse (aviso `3d_stale`) hasta volver a entregarla.

**Reparto.** La historia v3 necesita dos nombres dichos en la narración. Si el proyecto solo tiene el reparto de relleno, salen de `submit_story_memory`.

**Encuadre.** En cuadrado y vertical, [framing.rs](../tools/ferimenty-3d/src/script/framing.rs) ajusta la cámara v3 a reparto, objeto y mallas en contacto durante toda la toma. Horizontal no cambia.

**Cupo.** Gratis (también sin cuenta ni licencia): 1 video 3D por día UTC. Premium con licencia firmada vigente: sin tope. Lo decide [ferimenty-account](../crates/ferimenty-account/src/quota.rs) y la reserva es atómica entre procesos mediante `estado.lock`. Se consume una vez por proyecto al producir el video y se devuelve si falla o se cancela. Entregar, validar y previsualizar no consumen. Con el cupo agotado, el ensamblado se detiene con `QuotaExceeded` y la hora de renovación. Sin puerto de cuota configurado no hay 3D. Límite honesto: el contador es local y se puede manipular borrando los datos, hasta que lo lleve el servidor.

**Automático.** El diseño con el modelo local solo se activa con `FERIMENTY_3D_AUTO=1` y está apagado por omisión. `FERIMENTY_3D_CINEMA`, `FERIMENTY_3D_PROFILE` (`compact` o `director`; presupuesto compacto inicial 3200, hasta 8000 tokens de diseño y 12 000 de dirección) y `FERIMENTY_3D_AA=2` siguen como opciones de desarrollo del flujo anterior.

**Plataformas.** Solo se probó en Mac arm64. Windows necesita binario nativo y validación propia. Para web, el motor debe ejecutarse en un backend que pueda iniciar procesos.

## Marcas de fonemas

En la ruta de diálogo se busca `assets/3d/<beat.id>.phones.json` con el valor exacto de `beat.audio.sha256`. Los intervalos son milisegundos locales del WAV original, ordenados, con final excluido.

```json
{"sha256":"HASH_DEL_AUDIO","phones":[[0,80,"m"],[80,180,"i"],[180,220,"sil"]]}
```

Si el hash cambia, hay solapamiento, el símbolo no existe o el documento excede el límite, se conserva la curva automática con aviso. La prueba `timed_phones_require_matching_voice_and_valid_intervals` pasa. Falta usarlo en un proyecto real y conectar un proveedor que genere marcas fiables; el TTS no produce el archivo.

## Comandos de verificación

Desde la raíz. El motor tiene su propio manifiesto Cargo. En este Mac se usó un directorio de compilación compartido.

```sh
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$HOME/.cache/cargo-target}"
cargo test --locked -p ferimenty-app -p ferimenty-scene -p ferimenty-render-plan -p ferimenty-account -p ferimenty-config -p ferimenty-adapter-mcp -p ferimenty-adapter-capture-chromium --lib
cargo test --locked -p ferimenty-account --test cuota_3d
cargo test --locked -p ferimenty --test scene3d
(
  cd tools/ferimenty-3d
  cargo clippy --release --locked --all-targets -- -D warnings &&
  cargo test --release --locked &&
  cargo build --release --locked
)
export FERIMENTY_3D_BIN="$CARGO_TARGET_DIR/release/ferimenty-3d"
"$FERIMENTY_3D_BIN" check < tools/ferimenty-3d/examples/avenue.json
cargo test --locked -p ferimenty --test motion_media external_3d_frames -- --ignored
cargo test --locked -p ferimenty --test scene3d end_to_end -- --ignored
```

La matriz completa consume más CPU. Reservarla para después de las pruebas cortas.

```sh
(cd tools/ferimenty-3d && cargo test --release --locked -- --include-ignored --nocapture)
cargo build --release --locked -p ferimenty -j 3
```

Antes de reemplazar entregas, comprobar audio y duración, caché, toma manual, narración sin movimiento labial, diálogo con y sin marcas, perfil compacto y director. Para Mac arm64, después de validar ambos ejecutables, copiar `ferimenty-3d` y `ferimenty` de `$CARGO_TARGET_DIR/release/` a `releases/Mac/ferimenty-3d` y `releases/Mac/ferimenty-core-3d`. Ejecutar `python3 tools/ferimenty-3d/package-mac.py` para regenerar el ZIP del motor. Esto no instala ni actualiza la aplicación gráfica. Guardar evidencia en `pruebas/` y actualizar [continuidad](continuidad.md) con entorno, comandos, resultados y pendientes.

### Elección 2D / 3D

`get_video_options` añade la pregunta `animation` cuando hay motor 3D (también con el cupo del día usado). Con
`decisions=confirmed_by_user` debe ir en `asked`. `create_project.animation` la guarda y `get_project_status` la
devuelve. Con `3d` hay que entregar y aprobar las escenas antes de `assemble_video`. El flujo completo del agente se mide con [flujo.py](../pruebas/3d-rapido/flujo.py).
