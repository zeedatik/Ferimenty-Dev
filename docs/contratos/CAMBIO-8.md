# Contrato v8. Esfuerzo del guion y memoria enriquecida

Cambio aditivo (proceso de docs/14 §4.4). `CONTRACT_VERSION` pasa de 7 a 8. Diseño, decisiones del dueño y resultados: [GUION-ESFUERZO](GUION-ESFUERZO.md). El esfuerzo cambia SOLO el guion; la generación de escenas sigue siendo Qwen3-4B instruct en dos etapas y no se toca.

## Qué cambia

| Capa | Cambio |
| --- | --- |
| Dominio | `ScriptEffort` (`low`, `medium`, `high`) y `ProjectSettings.esfuerzo: Option<ScriptEffort>` (`skip_serializing_if = "Option::is_none"`). `modo_guion` se conserva. Esfuerzo efectivo = `esfuerzo` o, si falta (proyectos v4 a v7), `fast` -> `low` y `thinking` -> `medium`. Los proyectos nuevos (`ProjectSettings::default()`) usan `low`. |
| Dominio | `ScriptVersion.continuity: Option<StoryContinuity>` (campo hermano de `story_memory`, que no cambia y sigue alimentando a las escenas): protagonista, personajes, localizaciones, objetos recurrentes, tono y motivos más `meta` (hash SHA-256 del texto, profundidad, extractor, arquitectura `B`, fecha). `MemoryDepth` (`basica`, `estandar`, `profunda`). |
| Dominio | `logic::effort` (`EffortPolicy`: rondas, umbral, razonamiento, profundidad y presupuesto de tiempo por esfuerzo), `logic::script_checks` (banda de longitud, cierre, protagonista, gancho, metatexto, idioma), `logic::rubric` (siete criterios de 0 a 2, puntaje calculado en código y vetos), `logic::memory_checks` (límites, consistencia con el texto, completitud) y `logic::hash::script_text_hash`. La constante de ritmo sigue siendo una sola: `WORDS_PER_SECOND = 2,7`. |
| Puertos | `LlmRole::MemoryExtractor` (modelo instruct). `PipelineService::refresh_memory(id, version?) -> JobId`. `HealthReport.esfuerzos_disponibles` (con `serde(default)`). |
| App | La etapa `guion` aplica la política del esfuerzo: el escritor entrega solo texto, el código lo valida antes de gastar al crítico (pre-gate), el crítico puntúa con criterios y vetos, y al cerrar el bucle el extractor lee el texto fijo de la mejor versión. Re-extracción automática al aprobar una versión sin memoria o con el hash cambiado; acción manual como job de la etapa `guion`. Avisos nuevos: `script_length_*`, `sin_protagonista_nombrado`, `gancho_*`, `script_hook_weak`, `metatexto`, `truncado`, `script_time_budget`, `memory_stale`, `memory_retry`, `memory_inconsistent`, `memory_fallback`. |
| Adaptador Ollama | `MemoryExtractor` usa `planner_model`. El techo duro del razonamiento sube a 4096 (modo alto); el tope por esfuerzo lo decide la política. Sin cambio de perfil. |
| HTTP | `ajustes.esfuerzo` en el alta y el parche (el servidor escribe también `modo_guion`: `low` -> `fast`, `medium` y `high` -> `thinking`; gana `esfuerzo`). `GET /api/proyectos/{id}/guion/memoria?version=` (vista fusionada con `memory_schema: 2` y `obsoleta`) y `POST` del mismo recurso (202 con `job_id`; repite la extracción sin tocar el texto). `GET /api/salud` añade `esfuerzos_disponibles`. |
| MCP | `create_project.effort` (`script_mode` queda como alias heredado); `run_stage` con `stage=script` y `memory_only=true` repite la extracción; `read_script` añade `memory` (vista fusionada con `memory_schema`) y `memory_stale`. Las 24 herramientas se mantienen. |
| CLI | `ferimenty run --effort low\|medium\|high`; `--script-mode` queda como alias heredado. |
| Front | Selector «Esfuerzo del guion» (tres opciones con estimación de tiempo; las no disponibles se muestran desactivadas con el motivo) y vista de solo lectura de la memoria extraída con el botón «Volver a extraer». |
| Playbook | Prompts `escritor_bajo`, `escritor_medio`, `escritor_alto`, `critico_rubrica` (+ `critico_rubrica_alto`) y `extractor_memoria`; se retiran `escritor` y `critico`. Sin dependencias externas nuevas (la tabla de `arch.rs` no cambia). |
| SQLite | Sin cambio de esquema: los documentos JSON admiten los campos nuevos. Pruebas: `v7_project_without_effort_opens_and_derives_it_from_the_legacy_mode` y `v8_effort_and_continuity_round_trip_through_sqlite`. |

## Compatibilidad

- Un proyecto v4 a v7 abre sin migrar datos: sin `esfuerzo`, el esfuerzo sale de `modo_guion`. Al guardarlo no se inventa `esfuerzo` ni `continuity`.
- Un binario v7 lee un proyecto v8: `ScriptVersion` y `ProjectSettings` ignoran los campos desconocidos. No se verificó con un binario v7 real; solo la lectura con el esquema actual de los documentos sin los campos nuevos.
- Cambio de comportamiento para proyectos `thinking` heredados: pasan a medio, donde el crítico es instruct (antes razonaba) y se usan los prompts nuevos. Solo afecta a un guion que se vuelva a generar.
- Rondas y umbral: al crear un proyecto con `esfuerzo`, si el cliente deja `umbral_aprobacion_guion` en 8,0 y `max_iteraciones_guion` en 5 (los valores heredados), se rellenan con la política del esfuerzo (bajo 7,0 y 2; medio 7,5 y 3; alto 8,0 y 4). Un valor explícito distinto prevalece. Los proyectos existentes conservan los suyos.
- El crítico antiguo (`{"score":...}`) sigue aceptándose.
- La vista `story_memory` que consumen la segmentación y las escenas no cambia: el extractor la rellena junto con `continuity`.

## Verificación

```sh
cargo test -p ferimenty-domain                 # validadores, política, rúbrica, memoria, hash
cargo test -p ferimenty-app --test script_effort
cargo test -p ferimenty --test script_mode      # mock de Ollama por esfuerzo
cargo test -p ferimenty-adapter-sqlite v7_project
node front/tests/contract.mjs
scripts/e2e.sh --profile fake
```

Resultados con el modelo real: [bench/twil/ronda5/resumen.md](../../bench/twil/ronda5/resumen.md).
