# Contrato v9. Edición y rehecho parcial por escena

Cambio aditivo (proceso de docs/14 §4.4). `CONTRACT_VERSION` pasa de 8 a 9. Pedido del dueño: cuando el proceso termina, el editor por línea de tiempo muestra lo que narra cada escena y permite rehacer SOLO esa escena de cuatro formas, y después reensamblar el MP4 (y las variantes) sin recalcular las demás. No cambia el modelo ni su selección.

## Decisiones

- La unidad es el beat (`scene_id` = `s` + número en MCP). Ninguna acción toca otro beat: la prueba compara el `Beat` completo (hashes de spec, PNG y audio) de todos los demás.
- Versionado inmutable de la imagen: `SceneState.historial` guarda copias (`SceneRevision`) de la escena que se reemplaza. Restaurar una revisión mueve la vigente al historial: nunca se pierde nada. Se conservan las últimas 10. Un PNG referenciado por la escena vigente o por una revisión nunca se sobrescribe: las recapturas usan `png/<scene>-<id>.png`. `ScriptVersion` no se modifica: la edición de narración vive en el `Beat`, no reescribe el guion aprobado ni invalida su memoria.
- Invalidación mínima: editar narración o voz invalida solo el audio de ese beat (por hash); editar el prompt o la spec invalida solo su PNG; la imagen no depende de la narración.
- Los validadores y el crítico avisan, no impiden: los hallazgos de la dirección editada (`validate_direction`), de la narración (vacía, larga) y de la imagen restaurada vuelven como `warnings`. Solo se rechaza lo que no se puede ejecutar (JSON inválido, spec que no compila, voz fuera del catálogo, revisión inexistente).
- Presupuesto de PNG (v6): ninguna acción añade PNG al proyecto (la revisión archivada no cuenta como imagen planificada).
- Extensión: `RegenMode::ApplyDirection` omite al director y entrega la dirección al autor; es el punto donde otro agente (calidad de escenas o modo LLM anfitrión por MCP) puede cambiar quién escribe la dirección o la spec sin tocar la UI ni los endpoints. `ScenePromptView` es la superficie estable de lectura.

## Dominio

| Tipo | Cambio |
| --- | --- |
| `SceneState.historial: Vec<SceneRevision>` | `serde(default, skip_serializing_if = "Vec::is_empty")`. `SceneRevision {n, motivo, archivada_en, spec, direction, spec_hash, origen, intentos, estado, informe, png}`. Motivos: `regenerada`, `plantilla`, `spec_manual`, `prompt_editado`, `rehecha`, `narracion_editada`, `voz`, `restaurada`. |
| `Beat.voz: Option<VoiceRef>` | Voz propia de la escena. `audio_input_hash` usa `beat.voz` o `ajustes.voz`; sin la voz propia el hash es idéntico al de v8. |
| `SceneDirection.user_note` | Indicación libre del usuario (≤ 400 caracteres). `render_author_input` la añade como «INDICACIÓN DEL USUARIO». |
| `EventKind::SceneEdited {beat_id, action}` | `narracion`, `voz`, `revertir`. Las demás acciones emiten los eventos de siempre de su job. |

## Puertos y casos de uso (`SceneEditService`)

`scene_prompt`, `check_direction`, `regenerate_image_with_direction`, `redo_scene`, `edit_narration`, `set_scene_voice`, `revert_scene_image`. `RegenMode::ApplyDirection(SceneDirection)`. Todas devuelven `SceneEditOutcome {beat, job_id?, warnings, obsoletos, reensamblar}` salvo las de lectura. Los jobs usan `Plan::Redo`, un único job (409 si hay otro) que ejecuta en orden: reescritura de la narración (opcional), dirección e imagen, voz. Cada paso guarda al terminar y emite `progress` con `beat_id`, `scene_ready` y `stage_started/completed`.

## Acciones: qué hacen y qué invalidan

| Acción | Qué ocurre | Invalida |
| --- | --- | --- |
| (a) Rehacer completa | Narración nueva con el LLM instruct (opcional; rol `Segmenter`, sin cambiar la selección de modelos), director + autor, captura y voz del beat. | PNG y audio de ese beat (se rehacen); el segundo plano se descarta si cambia la narración. |
| (b) Editar narración | Guarda el texto; `regenerar_voz` (por defecto sí) lanza su voz; `regenerar_imagen` (por defecto no) rehace dirección e imagen. Sin ellas el audio queda obsoleto. | Solo el audio. Aviso `image_not_regenerated` si no se pide la imagen. |
| (c) Cambiar voz | `voice_id` del catálogo vigente (`GET /api/voces`) o `null` (vuelve a la del proyecto); `regenerar` por defecto sí. | Solo el audio de ese beat. |
| (d) Editar prompt | Dirección editada (más `user_note`) y `PUT`: el autor escribe la spec con ella, se valida (`autofix`), se captura un PNG nuevo. La dirección no se reescribe aunque falle (no hay reintento del director). Sin título, se usa el concepto en mayúsculas. | Solo el PNG de ese beat; el anterior pasa al historial. Si la spec resultante y el PNG son idénticos, no se añade revisión. |
| Revertir | Restaura una revisión (spec, dirección, PNG) sin recapturar; la vigente queda archivada como `restaurada`. | Nada si el PNG sigue vigente; si cambió el estilo o el compilador queda obsoleto (aviso `image_stale`). |
| Guardar spec (`PUT .../spec`) | Ahora archiva la spec reemplazada (`spec_manual`) si cambió. | Solo el PNG. |

El MP4 queda obsoleto (`etapas[assemble].obsoleta`, `reensamblar: true`). Se reensambla con `POST /etapas/ensamblar` (maestro) y `POST /exportaciones` (variantes) o `assemble_video`. El ensamblador reutiliza por clave (`cache_key`: PNG, WAV, cámara, tamaño, fps y frames) los clips ya renderizados; ahora las exportaciones comparten caché por resolución (`work/exports/<ancho>x<alto>/.clips`) y el informe trae `clips_total` y `clips_reused`. Límite: el redondeo a frames es acumulado (`snap_frames`), así que cambiar la duración de un audio puede cambiar los frames de los clips siguientes y recalcularlos; un cambio que no altera duraciones (imagen) recalcula solo ese clip.

## HTTP (bajo `/api/proyectos/{id}/escenas/{beat}`)

| Ruta | Cuerpo -> respuesta |
| --- | --- |
| `GET /prompt` | `ScenePromptView {scene_authoring, brief, direction, direction_stale, spec, director_prompt, author_prompt, png, warnings, revisions[]}` |
| `POST /prompt/validar` | `{direction}` -> `DirectionCheck {direction, warnings, author_prompt}` (no guarda) |
| `PUT /prompt` | `{direction}` -> 202 `{lanzado, job_id, warnings, obsoletos, reensamblar, beat}` |
| `POST /rehacer` | `{narracion?:false, imagen?:true, voz?:true}` -> 202 (422 si las tres son falsas) |
| `PUT /narracion` | `{texto, regenerar_voz?:true, regenerar_imagen?:false}` -> 200 sin job, 202 con job |
| `PUT /voz` | `{voice_id:string\|null, regenerar?:true}` -> 200 o 202 (422 voz desconocida) |
| `POST /imagen/revertir` | `{revision}` -> 200 (404 si no existe) |

Los PNG de revisiones se sirven por `/media/proyectos/{id}/png/{archivo}` (nombre de `png.ruta`). Errores y 409 `STAGE_RUNNING` como el resto. Eventos SSE: `progress` con `beat_id` por escena, `scene_ready`, `scene_edited`.

## MCP (30 herramientas: las 24 de v8 más 6)

`get_scene_prompt`, `edit_scene_prompt` (`direction`, `dry_run`), `edit_scene_narration` (`text`, `regenerate_voice`, `regenerate_image`), `set_scene_voice` (`voice_id` o null, `regenerate`), `redo_scene` (`narration`, `image`, `voice`), `revert_scene_image` (`revision`). `get_scene_preview` acepta `revision` para ver una versión anterior. Todas con `project_id` y `scene_id`, esquema estricto y anotaciones. Resultado: `{scene_id, job_id, status, warnings, stale, reassemble_needed, next_steps}`.

## Compatibilidad con v4 a v8

Sin migración de datos: `historial`, `voz` y `user_note` faltan en proyectos antiguos y serde los lee vacíos; no se escriben mientras estén vacíos (prueba SQLite). Un proyecto en modo `single` (v6) también se edita: `ApplyDirection` usa siempre el autor de dos etapas. Un binario v8 ignora los campos nuevos. Cambio de comportamiento: las exportaciones ya no borran su caché de clips y la carpeta temporal por job desaparece.

### Decisión: proyectos `single` (2026-11-24)

En `single` no hay director de escena, así que no existe un prompt del autor guardado: `GET .../escenas/{beat}/prompt` responde 200 con `direction` y `author_prompt` nulos, y trae `spec`, `png`, `scene_authoring` y `revisions`. Se descartó devolver 409/422: el editor sigue siendo útil porque `PUT`/`validar` aceptan una dirección escrita a mano y la regeneración usa el autor de dos etapas (crea revisión e historial, igual que en `two_stage`), y rehacer narración, imagen y voz no depende de la dirección. Lo que no se puede en `single` es ver «el prompt que generó la imagen», porque nunca existió; para eso hay que usar `two_stage`. La UI (`escena-prompt.js`) lo explica en un aviso accionable. `scripts/e2e-escenas.mjs` ramifica por `view.scene_authoring`: en `single` comprueba `direction`/`author_prompt` nulos y que hay spec, y parte de una dirección escrita a mano; el resto del recorrido (historial, revertir, reensamblado) es idéntico. Prueba Rust: `single_authoring_shows_the_spec_and_still_allows_writing_a_direction`.

## Verificación

Entorno de las pruebas: macOS arm64, perfil `fake` (LLM, voz, captura y ensamblador simulados), `cargo -j2`.

```sh
cargo test -j2 -p ferimenty-app --test scene_edit          # 8 casos; el del prompt compara los demás beats completos
cargo test -j2 -p ferimenty-adapter-http                    # rutas y códigos
cargo test -j2 -p ferimenty-adapter-mcp                     # 30 herramientas y esquemas
cargo test -j2 -p ferimenty-adapter-sqlite v9_scene
node front/tests/contract.mjs
scripts/e2e.sh --profile fake --http    # incluye scripts/e2e-escenas.mjs
scripts/e2e.sh --profile fake           # añade el recorrido MCP de las 6 herramientas
scripts/e2e.sh --profile fake --ui      # editor a 390, 1100 y 1280 px (Brave headless)
```

## Pendiente

- Con el LLM real: la reescritura de narración y el autor con `user_note` no se midieron (solo fakes); la calidad depende de Qwen3-4B instruct.
- La reescritura de narración recarga el modelo antes de la etapa de escenas (dos cargas pesadas en «rehacer completa»).
- Sin historial de la narración ni de la voz (solo de la imagen); el segundo plano (`scene_after`) no se versiona.
- El front no recorta la lista a 10 revisiones nuevas más allá del tope del servidor y no ofrece comparar dos revisiones entre sí.
- Pruebas de la UI con Brave solo contra el perfil fake y los mocks (`front/mocks/server.mjs` imita las rutas nuevas).
