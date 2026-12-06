# Escenas en dos etapas: SceneBrief, director y autor

Contrato [v7](CAMBIO-7.md). Decisión del dueño (2026-11-19): la generación de escenas usa siempre Qwen3-4B instruct con dos etapas (director, autor) como comportamiento predeterminado de los proyectos nuevos y de los perfiles reales, sin depender del esfuerzo del guion. `single` (una llamada que devuelve `{direction, spec}`) queda como compatibilidad técnica: proyectos v6, fakes y diagnóstico.

Desde el 27 de noviembre, el formulario de proyectos nuevos coincide con el valor predeterminado de la API y preselecciona dos etapas. Los proyectos en una llamada conservan su modo. En los perfiles reales, `single` pide el plan visual y la spec en una respuesta con JSON Schema a través del puerto LLM. Usa la preparación de spec y la resolución de objetos compartidas con las dos etapas. Si el primer intento devuelve un objeto que no se puede leer como dirección y spec, puede recuperarse con la autoría de dos etapas.

## Flujo

```
beat + memoria aprobada + estilo + tono + lienzo + catálogo (+ hallazgos previos)
        │  compose()  (Rust, puro, determinista)          ETAPA 0
        ▼
   SceneBrief ──► LLM «director»  ──► SceneDirection ──► validate_direction (Rust)   ETAPA 1
        │              ▲  hasta 2 llamadas, con hallazgos estructurados
        │              └─ si agota: la escena sigue en `single` (aviso `direction_degraded`)
        ▼
   SceneBrief + SceneDirection ──► LLM «autor» ──► SceneSpec        ETAPA 2
                    título impuesto por Rust ► validate/autofix ► coherencia con la dirección
                    corrección solo de la etapa 2 (rol SceneFixer, misma carga)
                    título que la compilación rechaza 2 veces ► se reescribe la etapa 1 (una vez)
                    intentos agotados ► spec válida aunque incompleta, o `fallback_spec`
```

Todo ocurre dentro de la misma fase LLM: una sola carga pesada (puerta `llm`), descarga confirmada antes de Chromium. El director usa el mismo modelo y el mismo `num_ctx` que el autor (otro `num_ctx` recargaría el modelo). Cancelar entre etapas termina el trabajo sin guardar escenas parciales. `intentos` cuenta llamadas por encima del primer par: una escena sin reintentos tiene `intentos = 1`.

Antes de descargar el modelo, Ferimenty puede pedirle un [dibujo vectorial de un elemento fuera del catálogo](ESCENAS-FIDELIDAD.md#dibujo-local-de-elementos-fuera-del-catálogo). Se cuenta por separado de los intentos de autoría de la spec y se guarda con ella.

## Etapa 0: SceneBrief

Si el beat declara personajes de la memoria por nombre, ese reparto determina las figuras visibles. Los nombres que aparecen en la voz desde fuera del plano se guardan en `offscreen_cast` y quedan excluidos al asignar figuras episódicas. Si faltan nombres explícitos en el reparto, el brief todavía puede recuperar personas mencionadas de la memoria del guion. [Composición de identidades](../../crates/ferimenty-playbook/src/brief.rs).

`ferimenty_playbook::brief::compose(&BriefInput) -> SceneBrief` (puro; `hash` = SHA-256 del JSON canónico sin el propio `hash`). Contenido: beat (narración, concepto, tipo, fase, emoción, duración, plantilla sugerida), `memory_source` (`approved`, `derived`, `none`), lugar/época/fondo, solo el reparto del beat (nombre, símbolo, ancla, accesorios), estilo (preset, acento, paleta, fondo de la fase), tonos (id y primera oración de la descripción del catálogo, hasta 3), lienzo (aspecto, resolución real, layout), catálogo con límites y hallazgos previos (hasta 4). Degradación: sin memoria aprobada el reparto se deriva de `personajes` del proyecto y el lugar queda vacío; sin personajes, `none`. Sirve a clientes MCP por `ferimenty://projects/{id}/scenes/{beat_id}/brief` y a HTTP por `GET .../escenas/{beat}/brief` (el `SceneBriefView` añade la dirección vigente y `direction_stale` si su `brief_hash` ya no coincide con el contexto).

Presupuesto de tokens (3 caracteres por token, medido en `rendered_inputs_stay_inside_the_documented_token_budget` con tres tonos, cuatro hallazgos y narración de tres frases): entrada del director ≤ 1100 tokens (medido 725), entrada del autor con la dirección ≤ 1700 (medido 1323). A eso se suman los prompts de sistema (≈ 1000 y ≈ 900 tokens) y la salida (director ≤ 640, autor ≤ 2048): caben en `num_ctx` 8192.

## Etapa 1: dirección

Esquema (`deny_unknown_fields`; `brief_hash` lo pone Rust):

```json
{"action":"","focal_point":"","composition":"","title":"","cast":[{"who":"","intent":"","size":"large"}],
 "props":[],"emphasis":"","data_point":null,"mood":""}
```

Validación en Rust (`validate_direction`; `parse_direction_pruning_props` poda los props inválidos en lugar de reintentar): textos ≤ 160 caracteres; `cast` ⊆ reparto del beat, todos los declarados presentes, ≤ 2, sin duplicados; `props` en el catálogo (ids, alias o etiqueta visible), ≤ 3 y solo los que la narración nombra o son accesorios del reparto; personaje nombrado en cualquier texto que no esté en el reparto ni en la narración (error); prop nombrado y no listado (aviso); título obligatorio, ≤ 7 palabras y ≤ 64 caracteres, sin palabras a distancia 1-2 de una conocida (vocabulario del brief más `vocab/es-comun.txt`), sin tilde u eñe omitida cuando la narración la trae, concordancia de «N de cada M» con el verbo; `data_point` presente en la narración y su cifra en el título; narración con «enorme/pequeño» exige un `large` y un `small`. Las palabras desconocidas sin vecino cercano no se pueden comprobar y pasan.

## Etapa 2: spec

Solo `SceneSpec`. Rust impone `title.text` desde la dirección, `phase`, `est_duration` y el fondo de la fase del estilo, poda los props que la dirección no eligió, valida, aplica `autofix`, reasigna slots superpuestos y comprueba coherencia: cada personaje y prop de la dirección en la spec y la relación de `scale` entre figuras grande y pequeña (`size_mismatch` lleva `fix`). Los avisos de coherencia que no se corrigen al agotar intentos quedan en el informe.

## Prompts

`director_escena.md` y `autor_escena_dos_etapas.md` (esqueleto JSON explícito, reglas de composición, escala y ortografía, ejemplo). `autor_escena.md` y `corrector.md` quedan para `single`.

## Pruebas

- `crates/ferimenty-playbook/tests/brief.rs`: determinismo y hash, tono/estilo/memoria/solo reparto del beat, degradación, presupuesto, regeneración con hallazgos, y validación de dirección.
- `crates/ferimenty-app/tests/two_stage.rs`: flujo feliz con una sola carga, etapa 1 inválida con reintento, etapa 2 corregida sin repetir la 1, degradación a `single` y respaldo, cancelación entre etapas, `single` intacto, vista del brief y dirección obsoleta, hallazgos previos en regeneración.
- `v6_project_without_scene_authoring_opens_as_single` (SQLite), `scene_director_shares_the_author_context_so_the_model_is_not_reloaded` (Ollama simulado), e2e fake HTTP y MCP en ambos modos con lectura del recurso `brief`.

## Traza de diagnóstico del LLM (FI.1.1 y FI.1.2)

Con `FERIMENTY_LLM_TRACE=<directorio>` el adaptador de Ollama se envuelve en `TracingLlm` (`crates/ferimenty-app/src/llm_trace.rs`) y cada llamada añade una línea a `<directorio>/llm-trace.jsonl`: el mensaje **exacto** de sistema y de usuario, `json_schema`, temperatura, `max_tokens`, razonamiento, la respuesta cruda, los tokens reales (`prompt_eval_count` y `eval_count`), el uso del contexto, el tiempo y el plano (`scope`; `scope_source` dice si viene del ámbito de la etapa, del `beat_id:` del mensaje o si falta). Está **apagada por defecto**, no cambia lo que se envía, solo escribe en disco local con permisos 0600 y contiene el texto del guion del usuario: bórrala antes de exportar o compartir. `python3 -I bench/fidelidad/trace_tokens.py <directorio>` resume tokens por rol frente a este presupuesto (el reparto sistema/usuario es una estimación por caracteres; el total y la salida son reales) y con `--metrics` produce el `MetricsReport` con `prompt_tokens` por plano.

## Contexto de secuencia del director (FI.2.1)

Con `FERIMENTY_SCENE_SEQUENCE_CONTEXT=1` (apagada por defecto) el brief lleva `sequence` (`crates/ferimenty-playbook/src/sequence.rs`) y el director lee, tras el contexto del beat, un bloque corto con hechos: `secuencia: plano k de N · fase`, la `idea del video` (≤ 200 caracteres), los **dos planos anteriores** con su narración recortada y **lo que de verdad se vio** (sujeto y lugar de su dirección, personajes y objetos que quedaron en su spec, o el marcador honesto), el concepto del plano siguiente y un resumen de sujetos, lugares y objetos de los últimos 3 planos. Solo mira planos anteriores: la escena vigente del propio plano (al regenerarlo) no cuenta. Entra al `hash` del brief (con la bandera apagada el brief y su `hash` son los de siempre). El autor no lo recibe. Presupuesto: ≈ 150 a 250 tokens estimados en un caso típico y ≤ 450 en el peor caso (texto del LLM recortado a 30 y 20 caracteres por elemento); lo fijan las pruebas de `crates/ferimenty-playbook/tests/sequence.rs`, que además fijan el mensaje exacto. No añade instrucciones: el prompt ya decía «cambia respecto de lo anterior» y ahora tiene lo anterior.

## Guardia de repetición en autoría y captura (B4)

Con `FERIMENTY_SCENE_REPEAT_GUARD=1` (apagada por defecto, `AppConfig::repeat_guard`) la etapa de escenas aplica dos comprobaciones de `ferimenty_scene::continuity`, solo a escenas automáticas (no a las que edita el usuario): (1) **autoría**: la spec candidata, ya con la guardia del sujeto y el aspecto aplicados, se compara con los cuatro planos anteriores en orden de video, incluidos los que se conservan al regenerar y nunca la escena vigente del propio plano (`repeat_findings`, con la visibilidad real del título); un hallazgo `repetition_blocked` provoca **un único reintento** del autor con la razón y, si persiste, queda como advertencia; (2) **captura**: la PNG se compara con las de los cuatro anteriores (`png_repeat_finding`); si es casi idéntica se intenta **una única recaptura** con otro anclaje (`reframe_repeat`, sin tocar arte, hechos ni texto) y gana la captura limpia que repite estrictamente menos (empate: la original); si el duplicado persiste, advertencia `repetition_blocked` en `/png`, y si gana el reencuadre, aviso informativo `repeat_reframed`.

## Hoja de hechos del director (FI.2.2)

Con `FERIMENTY_SCENE_FACT_SHEET=1` (apagada por defecto) el brief lleva `facts` (`crates/ferimenty-playbook/src/facts.rs`) y el director lee, antes del catálogo, una línea con los hechos de la narración del plano: `sujeto`, `objetos`, `atributos` (color, cantidad, tamaño), `lugar`, `ausentes (no mostrar)` y `cambia` (lo que aparece respecto de la narración del plano anterior). Es el port a Rust de `bench/fidelidad/libro_hechos.py` (`libro_hechos@2`); se comprobó que ambos extractores dan el mismo resultado en 297 textos reales de las corridas de F0.6. Es léxico y heurístico (determinantes y sustantivo, colores, números, tamaños, «sin X», «no usa X»): no entiende gramática ni sinónimos y **no extrae la acción**. **El sujeto nunca es un lugar ni algo negado**: es el primer sujeto de la narración que no es un sustantivo de lugar o paisaje ni un lugar que ya conoce la memoria del guion. Entra al `hash`; el autor no la recibe. La guardia del sujeto (B3) lee `facts.subject`, `facts.absent` y `facts.objects` cuando existen. Presupuesto: ≤ 150 tokens estimados añadidos (`crates/ferimenty-playbook/tests/facts.rs`, que además fija el mensaje exacto).

## Lugares de la historia para el director (FI.2.3)

Con `FERIMENTY_SCENE_FREE_PLACE=1` (apagada por defecto) el brief lleva `places` (hasta 3 lugares de la memoria enriquecida del guion aprobado, el principal primero, con luz, hora y clima recortados) y el director lee, antes del catálogo, `lugares de la historia: faro de la costa (cálida, noche, tormenta); …`. Es **solo contexto**: el prompt del director sigue diciendo que `place` es «un fondo ambiental del catálogo» y esa contradicción (C4 de la [auditoría](FIDELIDAD-AUDITORIA-PROMPTS.md)) se resuelve en FI.2.4, en otra vuelta. Sin memoria aprobada no hay lugares y el brief no cambia. Si el director escribe un lugar que el catálogo no puede dibujar (no se resolvió a un fondo `bg`), la escena lleva el aviso informativo `place_unmapped` en lugar de perder el dato en silencio. El **fondo dibujado por lugar** y que dos lugares distintos nunca compartan fondo son de B (F4.4 y F5.5).

## Casting del guion que conserva al protagonista (C11)

Con `FERIMENTY_SCRIPT_KEEP_SUBJECT=1` (apagada por defecto) el aviso `REPARTO:` del escritor distingue: una persona sin nombre recibe un nombre del reparto, pero **un animal, un objeto o una criatura se conserva como protagonista** y no se cambia por una persona ni recibe nombre de persona. Con la bandera apagada el texto es el de siempre (`script_prompts::casting_hint`). Es un cambio de prompt del escritor; se mide aparte del contexto del director.

## Prompt v2 del director con módulos (FI.2.4)

Con `FERIMENTY_SCENE_PROMPT_V2=1` (apagada por defecto) el sistema del director es `playbook::prompts::director_system_v2(brief)`: el núcleo (`director_v2_nucleo.md`), los módulos condicionales que pida el brief y seis ejemplos, en vez de `criterio_visual.md` + `director_escena.md` (≈ 5 100 tokens estimados). Detalle, disparadores y contradicciones que corrige: [auditoría de prompts](FIDELIDAD-AUDITORIA-PROMPTS.md#estado-de-las-correcciones-fi24). Es un cambio de **prompt** sin cambio de contexto: se mide en su propia vuelta, no junto a las banderas de contexto. Los tamaños los fija `crates/ferimenty-playbook/tests/prompt_budget.rs` y `prompt_v2.rs`. El autor y el crítico no cambian.

## Pendiente documentado

- Edición de la dirección por el usuario antes de regenerar: no existe un `RegenMode` que la acepte; el front la muestra en solo lectura.
- Predeterminado por perfil (`[scenes]` en el TOML): el modo es un ajuste del proyecto; los proyectos nuevos usan `ProjectSettings::default()`.
- La ruta «dirección culpable» (título rechazado por la compilación dos veces) solo tiene prueba unitaria de su criterio: el `autofix` repara los títulos largos antes de llegar a ella.

## Resultados con Qwen3-4B instruct real (ronda 4)

[Resumen y hojas](../../bench/twil/ronda4/resumen.md). Seis escenas por modo (tres narraciones de la ronda 3 y tres nuevas, dos estilos y dos aspectos, memoria y tono reales), una sola carga pesada por ejecución:

| n = 6 | `single` | `two_stage` (final) |
| --- | --- | --- |
| Válidas al 1.er intento | 0/6 (todas por `composition` > 160 caracteres) | 6/6 (media de siete pasadas de ajuste: ≈ 4,1/6) |
| Respaldos | 1 | 0 |
| LLM por escena (media, sin carga) | 77,1 s | 56,5 s |
| Etapa de 3 escenas con captura | 231 y 261 s | 164 y 197 s |
| Tokens generados por escena | 1056 | 440 |

Estimación de un video de 12 escenas: ≈ 12 min con `two_stage` frente a ≈ 16 min con `single` (tasa de reintentos medida). El ajuste se hizo sobre la misma muestra y hay ruido de muestreo; la calidad de composición y de títulos no mejora de forma clara. Detalle y veredicto en el resumen de la ronda. Hallazgo de perfil: `keep_alive = "0"` recargaba el modelo en cada llamada; `dev-mac` usa ahora `5m` y la descarga la hace el turno pesado.
