# Ilustración con una IA externa

## Cliente externo en el contrato v15

El MCP expone 50 herramientas en total. La [guía de uso](../../deploy/mcp/README.md#herramientas-50) incluye un ejemplo de brazo y agarre. Las rutas de ilustración clásica continúan disponibles.

1. Consulta `get_video_options` y conserva los valores explícitos. La marca de instalación, los subtítulos y los títulos de la escena son independientes. `motion.rig.hide_titles` solo oculta los títulos editoriales del plano.
2. Usa `get_illustration_tasks.art_budget` y el esquema de `submit_scene_art` para planear la entrega. La prueba con `dry_run` no guarda ni certifica el cumplimiento narrativo. El nivel cinematográfico admite PNG incrustados y paralaje. `generate_art_asset` permite reutilizar grano y bronce mediante `use` con un id de biblioteca.
3. En un plano animado declara los grupos visibles del SVG en `motion.rig`. Los ojos contienen sus pupilas. Los contactos usan coordenadas locales y tolerancia en píxeles de salida. El motor mide la distancia durante el intervalo declarado. Más de dos fotogramas consecutivos fuera de tolerancia dan lugar a un aviso específico de agarre, muñeca o alcance. Una pérdida más breve también queda registrada.
4. Pide `review_motion=true` al guardar. Las tres miniaturas ayudan a valorar la pose. `review_saved` informa de la persistencia del informe y `visual_review_complete` permanece en falso. Revisa con `get_scene_preview` los instantes críticos. La detección de caras repetidas depende de las identidades y piezas declaradas. La detección de texto considera los títulos de la escena y requiere comprobar aparte las superposiciones finales.
5. Repite cada id de continuidad en planos contiguos. Si cambió fuera de cuadro, explica el motivo en `reason`. Consulta `list_scenes(audit=true)` antes del montaje. El manifiesto de exportación aporta hashes, revisiones y avisos. La recuperación del proyecto completo requiere también los recursos editables.

## Quién hace qué según el modo (`ajustes.ia.mode`)
| Modo | La IA local | La IA externa |
|---|---|---|
| `hibrido` (predeterminado) | Todo. | Solo las escenas **marcadas**, con la memoria del proyecto. |
| `optimizado` | Guion, voz y estructura. | **Todas** las ilustraciones, como SVG que la app saneada. |
| `detallado` | La estructura y el montaje. | Guion, crítica e ilustraciones (el guion sigue el flujo actual de `write_script`). |

## Marcas de escenas a mejorar (híbrido)
La app marca sola, con motivo visible, las escenas con un defecto medible (`ferimenty_domain::logic::marks`): `placeholder` (el sujeto no se pudo dibujar), `subject_missing` (falta el sujeto, plano vacío o icono sin relación), `repeats` (se parece a otro plano) y `low_coverage` (el dibujo cubre poco). Si hay varios, manda el más grave. La persona puede añadir las suyas (`manual`); una marca manual manda sobre una automática del mismo beat, y una escena ya arreglada deja de estar marcada.

## Qué recibe la IA externa
`get_illustration_tasks` (MCP) o `GET /api/proyectos/{id}/ilustraciones` devuelve `mode`, el estilo propio de la persona (`description` y referencias), el lienzo, las **reglas del dibujo** y una tarea por escena con su narración, la de las dos escenas anteriores (`previous`) y la siguiente (`next`), concepto, sujeto, motivo y si ya tiene spec, más la memoria de la historia (`story_memory`: personajes con su aspecto, lugares, época y tono) como contexto para ilustrar con coherencia, no como límite. Las imágenes de referencia se leen con `get_style_reference` (devuelve la imagen para que la IA la vea y la analice).
Reglas del dibujo: un solo sujeto grande y centrado, `viewBox 0 0 100 100`, hasta 16 KiB y 40 nodos, solo `g path circle ellipse rect line polyline polygon use defs linearGradient radialGradient stop`, colores como `var(--tok-NOMBRE)` con un nombre de la paleta del estilo; sin texto, scripts, imágenes ni estilos externos.

## Entrega: `submit_scene_illustration`
El SVG pasa por el mismo saneador que el dibujo local (`sanitize_svg`). Si se rechaza, la respuesta lleva los errores con pistas y no se guarda nada. Si se acepta: la escena pasa a plantilla `prop-focus` con el dibujo como protagonista (`resolved_by = free`), sin personajes ni otros objetos; se valida, se captura de nuevo (la versión anterior queda en el historial), se quita su marca y el proyecto queda `EDITADO`. `expected_version` aplica concurrencia optimista. Si la escena todavía no tiene spec se pide generar las escenas antes (`scene_not_ready`).

## Superficie
- **MCP** (37 herramientas): `get_illustration_tasks`, `submit_scene_illustration`, `mark_scenes`, `get_style_reference`; prompt `illustrate_scenes`. `create_project` exige `decisions` y acepta `voice_mode`, `ai_mode` y `style_description`.
- **HTTP**: `GET` y `PUT /api/proyectos/{id}/marcas`, `GET /api/proyectos/{id}/ilustraciones`, y la subida de referencias (`/estilo/referencias`).
- **Interfaz**: «Escenas para mejorar con tu IA» en la pantalla del proyecto (las automáticas con su motivo y no editables; las demás se marcan a mano).

## Qué falta
- **Vincular la IA** (MCP, CLI o clave de API) y su consentimiento: hoy el modo se guarda y la sección dice que aún no hay IA vinculada. Una IA por MCP ya puede trabajar sin vínculo porque es ella quien llama.
- Sin tope de tokens: cada persona decide cuánto gasta su IA (el campo antiguo `token_budget` se lee y se ignora).
- **Entrega por HTTP** (`submit_illustration` solo existe por MCP).
- **Calidad de los dibujos reales**: la prueba usa óvalos de ejemplo; no se ha medido qué tan bien ilustra una IA grande real con este flujo.

## Una o varias ilustraciones por narración

La IA decide cuántas ilustraciones necesita cada idea. Si una basta, una; si la narración cuenta un cambio, un contraste o una secuencia, la divide con `define_beats` en dos o más beats seguidos, cortando en la palabra donde cambia lo que se ve: el audio real fija cuándo aparece cada dibujo y cada uno dura lo que su parte narrada (sin tomas menores de 1,5 s). En el plan visual (`plan_scene_visuals`), la segunda toma de una misma idea lleva `before_after: true`: puede repetir plano y lugar de la anterior, pero `different_from_previous` debe decir qué cambió. Sin esa marca el servidor sigue rechazando dos escenas seguidas con el mismo plano y lugar.

## Escenas completas y capas PNG · 2026-12-14

Las reglas de fragmentos siguen vigentes para `submit_scene_illustration`. Para `submit_scene_art`, el nivel estándar admite 96 KiB, 600 nodos y 40 pistas de 16 claves. El cinematográfico admite 400 KiB, 3000 nodos y 120 pistas de 32 claves. Las bibliotecas admiten 200 KiB y 1500 nodos o 640 KiB y 5000 nodos respectivamente. Con las piezas expandidas los topes son 480 KiB y 4000 nodos o 1536 KiB y 12000 nodos. Consulta los consumos y el alcance de la revisión en la [guía MCP](../../deploy/mcp/README.md#revisión-de-arte-y-movimiento-por-escena).

En cinematográfico se puede definir una pieza con `<g id="retrato"><image width="640" height="480" href="data:image/png;base64,…"/></g>` y colocarla con `<use href="#retrato"/>`. Sustituye los puntos suspensivos por los datos PNG. Admite transparencia. Las cuatro imágenes como máximo incluyen las definiciones copiadas de la biblioteca. El límite de bytes se aplica también a la recodificación. Cada escena guarda la versión que usó. Si reemplazas la pieza, vuelve a entregar las escenas que deban actualizarse. La importación no genera fotografías ni reconstruye zonas ocultas de un personaje.

## Acciones y planos contiguos

En `motion.rig.actors[]`, la lista `verify` asocia cada gesto a una parte concreta del SVG. Por ejemplo, para comprobar un parpadeo y una ceja durante la reacción se puede usar este actor.

```json
{
  "root": "ana",
  "identity": "ana",
  "face": "cara",
  "parts": ["ojo", "ceja"],
  "action": "parpadea y levanta una ceja",
  "verify": [
    {"part":"ojo","test":"blink","interval":[0.2,0.6]},
    {"part":"ceja","test":"move","interval":[0.4,0.8],"min_px":2}
  ]
}
```

- `move` y `hold` miden desplazamiento relativo al cuerpo descontando la cámara. En `hold`, `min_px` es la tolerancia máxima. Para un pie apoyado en el suelo, usa además un contacto `support` entre la suela y un ancla del piso durante el apoyo. Alterna los intervalos y revisa el cambio de peso.
- `blink` comprueba cierre y reapertura del grupo. `pose` exige un cambio visible de vista. `rig.poses` recibe grupos hermanos en `views` y claves `{t,view}`. Prepara una vista adicional para el perfil. `rig.landmarks` acepta `target`, `pivot` y claves con `t`, `offset` y `scale` por eje. Los desplazamientos se limitan a 12 unidades y la escala a 0,85–1,15.
- En un contacto, `relative_to` con `part` y `fraction` sustituye la tolerancia fija por una fracción del ancho visible de referencia. Prueba 0,05 para la cara o 0,10 para una muñeca y calibra con el dibujo. Usa `edge_entry` en la unión `wrist` cuando la manga sea el origen y tenga que cruzar un borde. Declara solo los intervalos realmente ocultos en `occluded`. Un contacto oculto durante toda la toma devuelve `NO_FRAMES`.
- `first_loss`, `loss.seconds`, `loss.source`, `loss.target` y `peak_frame` localizan una separación. Solicita una vista con `times` calculado como índice dividido por `total_frames`. Para revisar un corte pide `get_scene_preview` con `cut_before=true` sobre la segunda escena. No combines esta consulta con `times` ni `revision`.
- Las identidades y referencias de cabeza repetidas generan `duplicate_with` y `duplicate_frames`. Declara `reflection` o `intentional_repeat` únicamente cuando el plano lo requiera. Las señales geométricas no permiten inferir por sí solas que un baile sea convincente.

## Fotografía y sustitución de piezas

Antes de extender un estilo al video entero, prueba fondo, metal y retrato. Con `get_scene_preview`, `compare_detail=true` y hasta cuatro tiempos, cada instante produce dos imágenes sin rótulos. La primera conserva la cámara, las pistas, los brazos y las vistas. La segunda añade ojos, ajustes de rasgos y paralaje. Este modo trabaja en memoria y no modifica el proyecto. La revisión final debe incluir los rótulos reales.

Para reutilizar una referencia propia del proyecto usa `generate_art_asset` con `kind=reference`, `reference_id` y `asset_id`. Solo admite PNG estático con al menos un píxel visible, hasta 2048 por lado y 16 MiB de datos decodificados. Revisa `original_size`, `resized`, `transparent` y `decoded_bytes`. El límite de la pieza codificada es 220 KiB. Para una máscara, referencia la pieza dentro de un elemento SVG `mask`. El mínimo de composición baja a seis nodos con dos capas PNG de al menos 256 por lado en nivel cinematográfico. Consulta siempre `usage.minimum_nodes` tras expandir las piezas.

Las entregas nuevas que utilizan la biblioteca conservan el SVG fuente y las huellas de las dependencias transitivas junto a la revisión. Una escena conserva su copia incrustada al cambiar la biblioteca. Consulta `asset_changes` mediante `list_scenes` con `audit=true`. Para actualizar una toma usa `submit_scene_art` con `refresh_assets=true`, `expected_version` igual a `project_revision` y primero `dry_run=true`. Omite `svg` y `motion`. Tras guardar vuelve a leer la versión. Si falta la pieza original de la biblioteca, la previsualización de la toma guardada sigue usando la copia incrustada. En proyectos anteriores sin fuente vinculada debe volver a entregarse el SVG.

## Agarre descentrado y muestras de material

Cuando el punto de agarre sea distinto de la muñeca, añade a la entrada de `motion.rig.arms` un campo `grip` como `{"xy":[22,6],"angle":15,"follow_rotation":true}`. Las coordenadas son locales al grupo de la mano y el ángulo se expresa en grados. Activa el seguimiento del giro para una manivela o una llave. El motor descuenta el desplazamiento del punto de agarre antes de calcular el codo y la muñeca. La revisión mide por separado el contacto y la articulación. Sin `grip` se conserva el comportamiento anterior.

Para probar un material antes de guardarlo, usa `generate_art_asset` con `preview_only=true`. La respuesta incluye un PNG y `saved=false`. Esa opción permite inspeccionar una alternativa aunque el id ya exista. Para guardarla, conserva los parámetros y la semilla y desactiva la vista previa. Comprueba la huella SHA-256 devuelta. El reemplazo de un id existente sigue requiriendo `replace=true`. La vista previa transmite la imagen al cliente MCP que la solicita.
