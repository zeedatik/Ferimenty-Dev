# Memoria de guion y dirección de escena

El guionista interno devuelve un objeto JSON con `text` (la narración que recibe el crítico y que continuará al TTS) y `story_memory`. Cada versión guarda ambos en el mismo agregado del proyecto en SQLite. `story_memory` es un campo opcional en datos persistidos y tiene esta forma:

```json
{
  "setting": {"place":"Camino del pueblo","era":"Actual","backdrop":"Sendero entre pinos"},
  "cast": [
    {"name":"Viajera","symbol_id":"cuerpo","anchor":"Sostiene su brújula","accessories":[]}
  ],
  "style": {"preset":"simple-eficaz","palette":["blanco","marino"]}
}
```

`setting` recoge lugar, época y fondo estable. `cast` admite hasta cuatro nombres y símbolos distintos, rasgos ancla y hasta tres accesorios del catálogo por personaje. `style` fija el preset seleccionado y uno a seis tokens de su paleta. Se rechazan claves inesperadas, narraciones debajo del mínimo y referencias fuera de catálogo. El guionista reintenta con el hallazgo y recibe la memoria anterior cuando reescribe un borrador. Un proyecto guardado antes del cambio conserva su flujo. El perfil fake puede seguir entregando texto plano. La escritura manual, incluida `write_script` MCP, crea una versión sin memoria en este contrato.

Para segmentar y autorizar la continuidad de escenas se usa la versión cuyo número ha aprobado el usuario. Un borrador posterior no reemplaza sus anclas. El segmentador recibe nombres y símbolos. El autor y el corrector reciben lugar, época y fondo, las anclas de los personajes declarados en el beat y la paleta si coincide con el preset vigente. El beat aporta narración, emoción, fase, tipo, concepto, aspecto y dimensiones reales del lienzo, incluidas las resoluciones personalizadas de los cuatro aspectos v5. Las plantillas y sus slots siguen siendo la fuente de las posiciones válidas.

El extractor de continuidad recibe también la idea original para conservar los rasgos visuales explícitos de las entidades que siguen presentes en el guion. El guion aprobado determina las entidades, la trama y cualquier cambio de aspecto que contradiga la idea. Las acciones transitorias pertenecen al beat, y las anclas guardan rasgos estables. Esta entrada se usa con cualquier adaptador del puerto LLM. [Prompt del extractor](../../crates/ferimenty-playbook/assets/prompts/extractor_memoria.md).

Si una escena automática asigna un atuendo a un personaje y la referencia de otro personaje visible es la única que lo describe, la etapa de apariencia retira esa asignación cuando el plano no menciona el atuendo. La narración del plano puede aportar una excepción. Las ediciones del usuario conservan prioridad.

## Dirección, spec y PNG

El autor y el corrector internos devuelven `{"direction": {...}, "spec": {...}}`. `direction` tiene tres campos breves, `action` (acción visible), `focal_point` (elemento que se lee primero) y `composition` (posiciones y relaciones). Cada campo admite hasta 160 caracteres y se persiste con la escena aceptada. `spec` sigue siendo el `SceneSpec` existente. El validador de la etapa interna exige el mínimo de reparto de la plantilla cuando el backend es real. El corrector recibe hallazgos estructurados y el candidato. El respaldo determinista y las escenas escritas por un cliente pueden carecer de dirección. El perfil fake acepta una spec histórica sin envoltorio.

Rust valida, compila a HTML/CSS/SVG estáticos y Chromium captura el PNG. Los fragmentos SVG que admite el contrato pasan por el sanitizador existente. La dirección describe decisiones visibles y queda fuera del código compilado. Los modelos se descargan antes de capturar, por la misma exclusión entre LLM y Chromium que usa el pipeline actual. La dirección admite edición posterior al volver a generar la escena.

El ejemplo de `title-infographic` indica una figura como mínimo y slots distintos para los accesorios. La guía de tamaños, jerarquía, ortografía, zona segura y catálogo va en el [prompt del autor](../../crates/ferimenty-playbook/assets/prompts/autor_escena.md). La ronda 3 usó SceneSpec como salida y renderizó con el compilador existente. En su muestra hubo 12/12 validaciones iniciales, 11/12 sin autofix y cero respaldos. La inspección todavía encontró títulos defectuosos y diferencias de escala y posición. El nuevo envoltorio de producción se comprueba con fakes y mocks, por separado de esa muestra. [Prompt R3](../../bench/twil/ronda3/autor_escena_detallado_v2.md) · [Resultados R3](../../bench/twil/ronda3/resumen.md)

## Lectura por MCP

- `read_script` agrega `story_memory` al leer la versión aprobada si la tiene. Si el preset seleccionado cambió, omite la subclave `style`. Una versión en revisión conserva sus párrafos y su estado de aprobación.
- El recurso `ferimenty://projects/{id}/beats` agrega `story_memory` de contexto común con `script_version`, `setting` y `style` cuando corresponde. Cada beat agrega `cast_memory` únicamente si coincide con sus personajes declarados.
- El recurso de informe `ferimenty://projects/{id}/scenes/{beat_id}/report` puede incluir `direction`. Un cliente con `submit_scene_spec` sigue entregando el objeto SceneSpec de siempre. Esta iteración mantiene las 24 herramientas.

## Decisiones de Trinity adoptadas

Trinity documentó SQLite como fuente de memoria porque la persistencia doble entre JSON y base de datos permitía divergencias, y enlazó hechos con su origen y aceptación. Aquí cada ancla queda en el snapshot transaccional de la versión que la produjo. La aprobación existente elige la fuente de continuidad. En la Mac de 8 GiB se conserva una sola carga pesada a la vez y se mantiene la descarga explícita al ceder el turno. Los presupuestos de razonamiento del guion y los perfiles de despliegue conservan su configuración. Referencias de diseño consultadas en el repositorio Trinity: `arquitectura_TwIL_v1_4.md` §V4.2.3, §V4.4.1–2 y §V4.5.2–3, y los README de `Sources/TrinityCore/Memory/` y `Sources/TrinityCore/Orchestration/`.

## Verificación reproducible

```sh
cargo test -p ferimenty --test script_mode
cargo test -p ferimenty-app --test behaviour scenes_use_the_approved_version_and_only_the_cast_for_each_beat
scripts/e2e.sh --profile fake
```

La prueba del adaptador entrega primero una narración sin memoria, espera el reintento con diagnóstico y verifica que SQLite conserva una única versión válida. El recorrido fake aprueba una versión anterior a otro borrador y comprueba que el autor recibe solo el lugar y el reparto pertinentes de esa versión. También verifica la persistencia de la dirección de escena. La asignación de dos imágenes para un beat y los cortes dentro de su audio se describen en el [contrato v6](CAMBIO-6.md).

Sobre el contrato v5 se verificaron Clippy estricto, 25 pruebas del servicio, 2 de Ollama simulado y N8 fake (20 beats, mismo guion, estado y tamaño de MP4 por HTTP y MCP). Una comprobación MCP stdio con un SQLite temporal que contenía dos versiones verificó la memoria de la versión aprobada, la ausencia de memoria del borrador y el filtro de reparto del recurso de beats.

### Muestra Qwen real del 19 de noviembre de 2026

En macOS, perfil `dev-mac`, se abrió un proyecto nuevo por MCP stdio con Qwen3-4B Instruct. El tema fue una viajera con gorra verde que encuentra una brújula en un sendero entre pinos. Se solicitó un video de 30 s, ocho beats y lienzo cuadrado de 512×512.

`run_stage(script)` y `approve_script` produjeron una versión con memoria aprobada en 190,4 s. `read_script` devolvió la memoria. Se repartió el texto en ocho beats desde el cliente MCP para comprobar una escena y se declaró `cuerpo` en el primero. El recurso de beats devolvió su ancla. `regenerate_scene(llm)` generó dirección, SceneSpec válida y un PNG real de 512×512 en 124,5 s. Ollama quedó descargado al terminar. El SHA-256 del PNG fue `5539d538fae0404f70f65c3924fe620e9ab1461ced05efb3815c1ea61198ba1f`.

La inspección del PNG confirmó la figura central `cuerpo` y la burbuja de pensamiento declaradas en la spec. La dirección mencionó pinos y gorra verde, detalles ausentes del PNG. La prueba verificó continuidad del símbolo y validez técnica, con fidelidad visual parcial. El alcance cubrió guion y una imagen; se omitieron la síntesis de voz y el video.

El proyecto guardó el objetivo de 30 s, que el código pasó al guionista y al crítico. El modelo escribió 330 palabras y el crítico calificó 10,0 sin mencionar el desvío. La rúbrica actual evalúa fidelidad, ritmo y gancho y carece de un criterio de longitud. La mejora acotada sería calcular una banda de palabras a partir de la duración y del ritmo de narración, hacerla explícita en ambos prompts y reportar fuera de banda antes de aprobar el guion interno.
