# Ilustración con una IA externa

Estado: **implementado** (2026-12-09): puerto, servicio, 4 herramientas MCP, 3 rutas HTTP, pantalla de marcas y prueba de punta a punta con Chromium y ffmpeg reales. **Sin IA vinculada todavía**: la app no llama a ninguna IA; una IA externa (Claude Desktop, Claude Code, Codex…) viene a por las tareas y las entrega. Complementa el [plan de modos de IA](PLAN-MODOS-IA-Y-CONEXIONES.md) y los [formatos de video y voz](FORMATOS-DE-VIDEO-Y-VOZ.md).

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
