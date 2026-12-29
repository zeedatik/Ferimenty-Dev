# Ferimenty por MCP

## Claude Desktop y otros clientes stdio

Compila el binario desde el repositorio con `cargo build --release -p ferimenty`. En Claude Desktop, abre la configuración de desarrollador y edita el archivo de configuración del cliente. Usa rutas absolutas para el binario, el perfil si es un TOML y la carpeta de datos.

```json
{
  "mcpServers": {
    "ferimenty": {
      "command": "/ruta/ferimenty/target/release/ferimenty",
      "args": ["mcp-stdio", "--profile", "fake", "--data-dir", "/ruta/ferimenty/data"]
    }
  }
}
```

Reinicia el cliente y selecciona `make_story_video` o `small_model_mode`. `ferimenty mcp` es equivalente a `ferimenty mcp-stdio` (alias). Los perfiles embebidos son `fake`, `media`, `media-voz` y `dev-mac`; `--profile` también acepta la ruta de un TOML (por ejemplo `deploy/profiles/fake.toml`). Stdio reserva la salida estándar para MCP. Los errores de arranque aparecen por stderr.

El perfil `fake` completa el flujo con adaptadores deterministas y genera archivos de prueba. Para trabajar con voz y video reales, usa un perfil con TTS, Chromium y ffmpeg configurados. `dev-mac` usa Qwen3-TTS cuando el modelo de voz está descargado (si no, `say`) y deja Ollama disponible para las herramientas de generación de Ferimenty. El flujo que envía sus propios guiones, beats y escenas usa `write_script`, `define_beats` y `submit_scene_spec`.

`create_project` acepta `story_depth` (`low`, `medium`, `high`) para controlar el desarrollo y el objetivo de palabras del guion generado dentro de la duración solicitada. Puede combinarse con cualquier `effort`. [Profundidad de la historia](../../docs/contratos/GUION-ESFUERZO.md#profundidad-de-la-historia).

## Conectar y guardar un Ollama asignado

Cuando el usuario pida vincular su modelo, confirma qué servidor y qué modelos quiere usar. Si el cliente puede editar archivos, copia un perfil real en un TOML local. Conserva voz y render y actualiza `[llm]` con `adapter = "ollama"`, la `base_url` indicada y los nombres exactos de `writer_model`, `planner_model` y `scene_model`. Puedes fijar `illustration_model` y `thinking_model` por separado. Para resolver el puerto desde el entorno, usa `base_url = "auto"` y un `OLLAMA_HOST` de loopback. El valor por defecto es el puerto 11434.

Ejecuta `ferimenty check-llm --profile RUTA_ABSOLUTA`. Si pasa, guarda esa ruta en los argumentos persistentes de `mcp-stdio` y reinicia el cliente para usar la nueva configuración. Para que Finder use el mismo perfil al abrir el bundle, guárdalo en `~/Library/Application Support/Ferimenty/perfil.toml` a partir de la plantilla incluida en `Contents/Resources/perfil-macos.toml`. Con `--profile` se puede elegir otro perfil para esa sesión. La configuración se edita en el perfil por el cliente que tenga acceso a archivos. Las herramientas MCP operan sobre los proyectos y modelos ya configurados. Consulta la [guía para usuarios](../../web/src/pages/modelo-local.html).

## Continuar un proyecto creado en la app

Si la persona ya usó **Nuevo proyecto**, encuentra su proyecto por nombre con `list_projects` y lee el recurso `ferimenty://projects/{id}`. Respeta el idioma, el lienzo, la voz, el estilo, el motor, `detalle_obra` y `calidad_visual` que figuran en sus ajustes. Usa el identificador existente durante el trabajo. El formulario y MCP guardan estas elecciones en el mismo modelo de proyecto. [Opciones de alta manual](../../docs/contratos/IA-EXTERNA-ILUSTRACION.md#alta-manual-y-opciones-de-mcp).

## Reutilizar personajes

Para continuar una historia elegida por el usuario, usa su identificador en `create_project.cast_from_project` y consulta `visual_cast` en `get_illustration_tasks`. Omite el argumento para empezar con reparto nuevo. La [guía de ilustración](../../docs/contratos/IA-EXTERNA-ILUSTRACION.md#continuidad-del-reparto) explica cómo aplicar las fichas. Para habilitar la [revisión de capturas](../../docs/contratos/ESCENAS-FIDELIDAD.md#revisión-visual-local-con-ollama) inicia el servidor con `FERIMENTY_LOCAL_VISION=1` y captura real.

En una continuación, elige piezas de `get_illustration_tasks.cast_assets` y cópialas con `define_art_assets.from_cast`. La [guía de importación](../../docs/contratos/IA-EXTERNA-ILUSTRACION.md#copiar-piezas-de-una-historia-anterior) describe las dependencias y los conflictos de nombres.

El campo `interaction_guide` de `get_illustration_tasks` explica [cómo dirigir las miradas, el diálogo, los abrazos y la entrega de objetos](../../docs/contratos/IA-EXTERNA-ILUSTRACION.md#interacción-en-una-ilustración).

## Herramientas (62)

Contrato vigente: v15 (`CONTRACT_VERSION` en `crates/ferimenty-domain/src/lib.rs`). La lista cerrada de 62 nombres está en `crates/ferimenty-adapter-mcp/src/schema.rs` y la fija la prueba `closed_list_of_62_tools`. Historial: 24 herramientas hasta el contrato v8, 30 con el editor por escena (v9, [CAMBIO-9](../../docs/contratos/CAMBIO-9.md)), 32 con el motor de voz (v14, [CAMBIO-14](../../docs/contratos/CAMBIO-14.md)) 36 con la ilustración por una IA externa 37 con `get_video_options` 38 con `submit_scene_art` y 40 con `list_my_styles` y `get_my_style_image` (la biblioteca de estilos de dibujo de la persona), 42 con `define_art_assets` y `list_art_assets` (piezas reutilizables que cada escena compone con `<use>`), 43 con `get_contact_sheet` (una sola imagen para revisar todas las escenas) 45 con `plan_scene_visuals` y `get_scene_plans` (el plan visual por escena que la IA escribe antes de dibujar y que el servidor revisa) y 47 con `review_script` (la IA revisa su propio guion con la rúbrica del crítico) y `submit_story_memory` (la memoria de la historia la entrega la IA con el aspecto verificado) y 49 con `plan_scene_motion` (el plan de movimiento por escena: qué se mueve, cómo y por qué según la historia, que `submit_scene_art` mide contra las pistas del dibujo con el motor animado) y 48 con `approve_visual_sample` (el máximo de imágenes por video sube a 200, el guion ya no se limita a 8000 caracteres, y `create_project.work_detail` low, medium o high fija cuánto se detalla una obra existente; `create_project.visual_tier` standard o cinematic abre el nivel cinematográfico de la skill `ferimenty-cine`: filtros acotados, patrones, mezcla de capas y escenas de hasta 400 KB) (la persona aprueba la muestra de personajes antes del lote y del ensamblado en temas reales) (la IA grande entrega la escena completa, a lienzo entero y con grupos que el motor anima, sin plantillas ni biblioteca), el punto de partida («hazme un video de X»): una propuesta completa y una sola pregunta, sin interrogar decisión por decisión ([IA-EXTERNA-ILUSTRACION](../../docs/contratos/IA-EXTERNA-ILUSTRACION.md)). `create_project` exige `decisions` (`confirmed_by_user` o `delegated_by_user`): la IA debe preguntar antes a la persona. Todas llevan anotaciones MCP; las 14 de solo lectura son `get_illustration_tasks`, `get_job`, `get_project_status`, `get_scene_preview`, `get_scene_prompt`, `get_style_reference`, `get_video_options`, `get_voice_engine`, `list_projects`, `list_scene_templates`, `list_scenes`, `list_voices`, `read_script` y `validate_scene`.

| Grupo | Herramientas |
| --- | --- |
| Proyecto | `create_project`, `list_projects`, `get_project_status`, `reopen_from`, `delete_project` (exige confirmación explícita del usuario) |
| Trabajos | `run_stage`, `run_all`, `get_job`, `cancel_job` |
| Guion | `write_script`, `read_script`, `approve_script`, `define_beats` |
| Escenas | `list_scenes`, `list_scene_templates`, `submit_scene_spec`, `validate_scene`, `capture_scene_png`, `get_scene_preview`, `regenerate_scene` |
| Editor por escena (v9) | `get_scene_prompt`, `edit_scene_prompt`, `edit_scene_narration`, `set_scene_voice`, `redo_scene`, `revert_scene_image` |
| Ilustración con IA externa | `generate_art_asset`, `define_art_assets`, `list_art_assets`, `submit_scene_art`, `get_illustration_tasks`, `submit_scene_illustration`, `mark_scenes`, `get_style_reference` |
| Voz | `list_voices`, `generate_voice`, `get_voice_engine` (v14), `forget_voice` (v14, exige `confirm: true`) |
| Video | `assemble_video`, `export_project`, `submit_montage`, `get_montage`, `import_render` |
| Animación 3D | `design_3d`, `submit_scene_3d`, `preview_scene_3d`, `approve_scenes_3d`, `submit_story_3d` |
| Idiomas y publicación | `create_language_variant`, `get_language_variants`, `get_publication_tasks`, `submit_publication` |

Las tres más recientes son `submit_montage`, `get_montage` e `import_render`: [montajes, portadas, idiomas y videos importados](../../docs/integracion-variantes-portadas-y-montajes.md).

Además hay 7 prompts (`make_story_video`, `small_model_mode`, `write_script_for`, `plan_beats_for`, `design_scene`, `fix_scene`, `review_video`), 14 plantillas de recurso `ferimenty://projects/{project_id}/...` (proyecto, `script`, `beats`, `video`, `words` y, por escena, `spec`, `png`, `brief`, `report` y sus variantes `after-*` y `png/2`) y 38 recursos estáticos del playbook con un directorio de datos vacío. Para comprobar la cifra con el binario construido:

```sh
printf '%s\n' '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"x","version":"1"}}}' '{"jsonrpc":"2.0","method":"notifications/initialized"}' '{"jsonrpc":"2.0","id":2,"method":"tools/list"}' \
  | target/debug/ferimenty mcp --profile fake --data-dir "$(mktemp -d)" | tail -1 \
  | python3 -c 'import json,sys; print(len(json.load(sys.stdin)["result"]["tools"]))'
cargo test -j2 --locked -p ferimenty-adapter-mcp closed_list_of_62_tools
```

### La réplica de voz no se ofrece por MCP

Subir una muestra y crear una voz propia (`POST /api/voces/propias`) solo ocurre desde la interfaz, porque la atestación de consentimiento la debe hacer una persona y no un agente. Por MCP un cliente puede ver el estado del motor (`get_voice_engine`), listar voces (`list_voices` añade `kind`, `quality`, `gender` y `requires_model`), usar una voz propia ya creada (`generate_voice`, `set_scene_voice`) y borrarla con confirmación (`forget_voice`). La descarga del modelo de 1,99 GB tampoco se lanza por MCP: se hace desde el selector de voz.

## Flujo de trabajo

1. Crea el proyecto y conserva `project_id`. Sigue `next_steps` y consulta `get_project_status` entre etapas.
2. Entrega el guion y revísalo con el usuario antes de `approve_script`. Envía beats con la narración aprobada y consulta `list_scenes` para obtener los identificadores de escena.
3. Genera voz y prepara una escena por vez. `submit_scene_spec` con `level: "full"` aplica autofix, valida el render y guarda el PNG listo para ensamblar. Con `level: "schema"` prepara la captura con `capture_scene_png`. Si recibes `isError: true`, corrige el campo que señala `path` usando `hint` y `fix` cuando estén presentes.
4. Ensambla el video. Cuando una herramienta devuelve `job_id`, consulta `get_job` hasta que el trabajo termine. Lee el recurso `ferimenty://projects/{project_id}/video` o copia los archivos a una carpeta nueva de `data/exports/` con `export_project`.

En videos de menos de 30 s `get_video_options` recomienda escenas en automático: salen de las frases del guion; `target_beats` se manda solo si la persona pide un número, y una IA que ilustra puede dividir la acción en más tomas con `define_beats`. Al crear un proyecto, `target_beats` pide una cantidad EXACTA de escenas (de 3 a 60; por defecto 20), `rhythm_seconds` (de 1,5 a 30) pide una imagen cada tantos segundos (N = duración / segundos) y `auto_scenes: true` deja que el segmentador elija entre un mínimo y un máximo; los tres son excluyentes ([contrato v15](../../docs/contratos/CAMBIO-15.md)). `effort` (`low`, `medium` o `high`; por defecto `low`) fija el esfuerzo del guion cuando Ferimenty lo genera con `run_stage` o `run_all`: `medium` y `high` requieren un perfil con modelo de razonamiento. `script_mode` (`fast`/`thinking`) queda como alias heredado (`fast` = `low`, `thinking` = `medium`) y se ignora si se envía `effort`. `read_script` devuelve además `memory` (memoria enriquecida con `memory_schema: 2`) y `memory_stale`; `run_stage` con `stage: "script"` y `memory_only: true` vuelve a extraerla sin cambiar el texto. El campo no interviene en `write_script`, que guarda el contenido enviado por el cliente. [Detalles del modo de guion](../../docs/contratos/CAMBIO-4.md).

`expected_version` usa la versión del proyecto de `get_project_status`. `create_project` reconoce un `client_request_id` repetido con los mismos argumentos durante la vida de ese proceso. `read_script` devuelve el texto persistido organizado por párrafos.

## HTTP streamable local

`ferimenty serve --profile deploy/profiles/fake.toml --mcp-http` habilita `/mcp` en el listener loopback del perfil. Configura el cliente con la URL `http://127.0.0.1:8787/mcp` y el encabezado `Authorization: Bearer <token>`. El token está en `data/mcp-token` (modo 0600 en Unix). El servidor acepta hosts loopback y el endpoint está destinado a clientes que se conectan sin un encabezado `Origin`.

El listener de N5/N7 usa HTTP en loopback. La generación y gestión de certificados TLS que describe el diseño de modo local queda pendiente. Usa stdio para Claude Desktop.

## Pruebas de aceptación

Desde el repositorio, con el binario de desarrollo construido:

```sh
node scripts/mcp-smoke.mjs --profile fake
node scripts/mcp-smoke.mjs --profile fake --legacy --comparison-only
```

Con el servidor HTTP activo en loopback:

```sh
node scripts/mcp-smoke.mjs --url http://127.0.0.1:8787/mcp --token-file data/mcp-token
```

La prueba imprime un resumen JSON con `tool_count` (32 en el contrato v14; comprobado el 2026-11-25 en macOS arm64 con el perfil `fake`). Con `--bin RUTA` se elige otro binario. La prueba moderna usa `server/discover` y metadatos por petición de MCP 2026-07-28. La prueba `--legacy` usa `initialize` de MCP 2025-11-25. El flujo manual verifica una spec rechazada, una corrección, la vista previa y el ensamble. El segundo proyecto comprueba el pipeline automático con el mismo caso que el smoke HTTP de Ferimenty.

El smoke opcional `scripts/e2e.sh --profile real --mcp` usa Ollama como cliente y los adaptadores reales de Mac. Arranca un proyecto nuevo y verifica el MP4 y los recursos. Consulta el [procedimiento y su alcance](../../docs/15-verificacion-medios.md#proyecto-nuevo-conducido-por-ollama-vía-mcp).


## Conectar tu IA sin editar archivos

`ferimenty connect` detecta Codex, Claude Code, Claude Desktop, OpenCode y OpenClaw y registra a Ferimenty como servidor MCP por stdio.

- `ferimenty connect --dry-run` muestra qué haría sin escribir nada.
- `ferimenty connect` configura las que detecte; `--client codex|claude-code|claude-desktop|opencode|openclaw` elige una.
- `--profile` (por defecto `dev-mac`) y `--data-dir` fijan el perfil y la carpeta de datos del servidor.
- Es idempotente. Hace copia de seguridad (`*.bak-ferimenty`) antes de tocar un archivo y conserva el resto de la configuración. Si ya hay un `ferimenty` distinto no lo pisa sin `--force`.
- Codex: edita `~/.codex/config.toml`. Claude Desktop: su JSON. Claude Code: ejecuta `claude mcp add --scope user`, porque su `~/.claude.json` está vivo y no se edita a mano.
- OpenCode: `~/.config/opencode/opencode.json` o `.jsonc`. Escribe `mcp.ferimenty` (forma de OpenCode 1, que OpenCode 2 sigue leyendo según su [guía de migración](https://opencode.ai/docs/migrate-v1/)); si el archivo ya usa `mcp.servers`, escribe ahí.
- OpenClaw: `~/.openclaw/openclaw.json`, en `mcp.servers.ferimenty`.
- En OpenCode y OpenClaw cambia solo esa entrada: orden y comentarios quedan igual. Fija 600 s de espera por herramienta (`generate_art_asset` tiene tope propio de 300 s y puede esperar turno). Si el archivo no se entiende (por ejemplo JSON5 con claves sin comillas), no lo toca y muestra el bloque para agregarlo a mano.
- No se leen `OPENCODE_CONFIG`, `OPENCLAW_CONFIG_PATH` ni `XDG_CONFIG_HOME`: con la configuración en otra ruta, agrégalo a mano.
- Reinicia la aplicación después. El servidor usa stdio, sin red.

### Idioma del video

Pasa `language: "en"` o `language: "es"` a `get_video_options` y `create_project`. `proposal.language` y las voces del resultado tienen en cuenta el idioma pedido. El cliente debe escribir narración, diálogo y rótulos visibles en el idioma del video y responder a la persona en el idioma de su conversación. Los subtítulos usan las palabras de la narración. Si el cliente omite `language`, una petición en inglés que se pueda reconocer propone inglés y los casos ambiguos conservan español como valor por defecto. [Voces y motor](../../docs/contratos/VOZ-QWEN-TTS.md#voces-de-inglés).

## Revisión de arte y movimiento por escena

Antes de ofrecer un video sin texto, comprueba `options.brand_watermark` en `get_video_options`. Un valor nulo indica que el servicio no informó el estado. `create_project.settings` distingue la marca configurada, los subtítulos y los títulos editoriales que dependen de la escena. También informa el lienzo, motor y nivel visual efectivos.

Para un SVG con fondo transparente consulta `get_illustration_tasks.background_guide`. El parámetro opcional [`assisted_background`](../../docs/contratos/IA-EXTERNA-ILUSTRACION.md#fondo-asistido-para-un-primer-plano-transparente) de `submit_scene_art` permite pedir un paisaje y sombras de contacto fijas. Si dibujas el fondo por tu cuenta omite el parámetro.

`get_illustration_tasks` devuelve `art_budget` para el nivel del proyecto. Prueba `submit_scene_art` con `dry_run: true` para medir el SVG, la biblioteca utilizada, las capas PNG y las pistas antes de renderizar. Revisa `usage.meets_minimum`. Esta llamada omite el plan editorial, la captura y la escritura.

Para una escena vigente con voz y motor `animated_html`, llama a `get_scene_preview` con los identificadores de tu proyecto y dibujo. Ejemplo de un agarre:

```json
{
  "project_id": "p1",
  "scene_id": "s01",
  "times": [0, 0.48, 0.6, 0.76, 1],
  "max_px": 640,
  "actors": [
    {"root": "ines", "identity": "ines_v1", "parts": ["antebrazo", "mano"]}
  ],
  "contacts": [
    {"source": "mano", "source_xy": [12, 9], "target": "llave", "target_xy": [5, 6],
     "interval": [0.48, 0.76], "max_px": 5}
  ]
}
```

- Sin estos campos se conserva el PNG estático y se puede pedir `revision`. El modo temporal devuelve de uno a ocho JPEG en orden de consulta, sin subtítulos ni marca de exportación. Los tiempos son fracciones de la duración, 1 selecciona el último fotograma y los índices empiezan en cero. Si solo envías actores o contactos se muestran inicio, centro y final. Las escenas con corte interno o que exceden el límite de animación usan la ruta estática.
- Cada ancla es un punto local del nodo SVG indicado. Para una pieza reutilizada identifica el grupo visible que contiene el `use`. Chromium transforma los puntos al lienzo original y comprueba hasta ocho contactos en todos los fotogramas del intervalo. La tolerancia del contacto se mide antes de reducir la vista previa. `MISSED_CONTACT` indica más de dos fotogramas consecutivos de separación. `BRIEF_GAP` indica una pérdida más corta. Consulta `first_loss`, `longest_run`, `peak_px` y `peak_frame`. `UNRESOLVED_ANCHOR` y `NO_FRAMES` requieren corregir los datos.
- Hasta 16 actores y ocho piezas por actor. `CAST_CLONE` compara las identidades declaradas entre raíces distintas y excluye `reflection: true`. No reconoce rostros. `PLAN_ART_MISMATCH` señala identificadores ausentes o piezas fuera de su raíz. `RIGID_ACTION` significa que ninguna pieza declarada cambió de transformación respecto del cuerpo. Revisa `moved` para encontrar qué articulaciones sí cambiaron. Las alternativas por opacidad se revisan visualmente.
- El informe conserva `visual_review_complete: false`. Una distancia correcta puede corresponder a una mano oculta o una pose imposible. Comprueba también los cortes y el video final.


## Clientes de pago y revisión de movimiento

El [ensamble maestro](../../docs/video-exportaciones.md) actualiza el estado de la app. Omite `formats` para pedirlo. Una petición de una sola salida idéntica al maestro de una parte también devuelve `output_kind=master`.

En cada estilo, termina el brazo con una sola bolita. En `rig.arms`, el grupo `hand` contiene únicamente un `circle`. Coloca el decorado detrás de los personajes y distingue los identificadores de las instancias y las piezas de biblioteca.

El perfil `detallado` permite que el cliente escriba y dibuje. En `optimizado` se encarga de las ilustraciones. Consulta `get_video_options` con la idea y las preferencias conocidas. Conserva la duración, el idioma y el formato acordados. Pregunta por separado por los subtítulos, los rótulos de escena y la marca cuando sean configurables.

En `animated_html`, prueba el SVG y las pistas mediante `submit_scene_art` con `dry_run=true`. Esta operación comprueba la geometría y los límites técnicos. La entrega definitiva también comprueba el plan. Este fragmento de `motion.rig` sigue el aro de una llave durante un agarre.

```json
{
  "arms": [
    {"upper":"brazo","lower":"antebrazo","hand":"mano","goal":"aro","goal_xy":[0,0],"shoulder":[85,290],"lengths":[95,80],"bend":1}
  ],
  "contacts": [
    {"source":"mano","source_xy":[0,0],"target":"aro","target_xy":[0,0],"interval":[0,0.5],"max_px":2,"kind":"grip"}
  ],
  "continuity": [{"id":"llave","start":"mesa","end":"Inés"}]
}
```

Dibuja los tres segmentos como grupos hermanos sin transformación propia. Cada segmento parte de su origen local y apunta hacia el eje X positivo. El objetivo debe moverse independientemente. Si la mano suelta la llave, anima un objetivo independiente de la llave para el resto del plano. El intervalo limita la comprobación del agarre. El brazo sigue su objetivo durante toda la toma.

Con `review_motion=true`, inspecciona las tres muestras y el informe tras guardar. Si aparece `review_error`, la entrega ya se guardó. Comprueba la versión antes de volver a escribir. Una consulta de `get_scene_preview` es de solo lectura. Para revisar cortes usa `list_scenes` con `audit=true`. En `cinematic`, `generate_art_asset` incorpora grano o bronce a la biblioteca local. Comprueba `options.art_generation` antes de ofrecer generación fotográfica.

Para comprobar el contrato sin consumir un servicio de pago ejecuta `node scripts/mcp-smoke.mjs --cinematic-only --bin RUTA_AL_BINARIO` con el perfil predeterminado de pruebas.

### Reapertura en otro perfil

`python3 -I scripts/copy-project.py PERFIL_ORIGEN ID PERFIL_NUEVO` copia un único proyecto local de una base v1 a una carpeta inexistente. Ejecuta la copia sin trabajos activos. Conserva el id dentro de la nueva base y verifica la revisión, los recursos de voz, los PNG y las huellas de los archivos. Excluye la cuenta, los trabajos, el control de IA y los temporales. La copia omite `work/` y los archivos `*.tmp`, rechaza enlaces en los recursos y en la base, y usa rutas con `/` en el manifiesto. El esquema v1 proviene del [mismo SQL que utiliza Rust](../../crates/ferimenty-adapter-sqlite/src/v1.sql). Desde la raíz del repositorio, `python3 -I scripts/tests/test_copy_project.py` comprueba la reapertura y los fallos con perfiles temporales.

Los modelos externos y las voces instaladas fuera del proyecto siguen dependiendo del equipo. La copia contiene el guion y sus recursos privados. Mantén la carpeta local.

Para una prueba con el simulador y un proyecto con PNG y MP4, `node scripts/mcp-smoke.mjs --bin BINARIO --data-dir PERFIL_NUEVO --reopen-copy ID` vuelve a abrir y exporta la copia. El [contrato de ilustración](../../docs/contratos/IA-EXTERNA-ILUSTRACION.md) describe el control de apoyos, la comparación de un corte y la actualización selectiva de recursos.

### Pruebas locales de revisión

- `node scripts/check-rig.mjs` ejecuta las comprobaciones de movimiento en Brave. Para otro Chromium usa la variable `CHROMIUM`.
- `node scripts/mcp-smoke.mjs --bin BINARIO --check-scenes escenas.json` valida las composiciones en un perfil temporal con lienzo horizontal cinematográfico. No guarda las escenas.
- `python3 scripts/scene-review.py CARPETA salida.html` genera un visor local para dos variantes validadas. La carpeta contiene `audio.m4a`, `escenas.json` y `ensayo.json`. Los dos JSON deben tener el mismo `fps` y una lista `scenes` con `scene_id`, `start` (primer cuadro), `end` (cuadro final excluido), `beat` (con `concept` y `narration`), `defs`, `svg` y `motion`. El visor contiene la voz y los dibujos. Trátalo como parte del proyecto privado.
- Para puntuar dos muestras de tres tomas de 12,2 segundos cada una, abre `scripts/revision-visual.html` en el navegador.
