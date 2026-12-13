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

## Herramientas (49)

Contrato vigente: v14 (`CONTRACT_VERSION` en `crates/ferimenty-domain/src/lib.rs`). La lista cerrada de 49 nombres está en `crates/ferimenty-adapter-mcp/src/schema.rs` y la fija la prueba `closed_list_of_49_tools`. Historial: 24 herramientas hasta el contrato v8, 30 con el editor por escena (v9, [CAMBIO-9](../../docs/contratos/CAMBIO-9.md)), 32 con el motor de voz (v14, [CAMBIO-14](../../docs/contratos/CAMBIO-14.md)) 36 con la ilustración por una IA externa 37 con `get_video_options` 38 con `submit_scene_art` y 40 con `list_my_styles` y `get_my_style_image` (la biblioteca de estilos de dibujo de la persona), 42 con `define_art_assets` y `list_art_assets` (piezas reutilizables que cada escena compone con `<use>`), 43 con `get_contact_sheet` (una sola imagen para revisar todas las escenas) 45 con `plan_scene_visuals` y `get_scene_plans` (el plan visual por escena que la IA escribe antes de dibujar y que el servidor revisa) y 47 con `review_script` (la IA revisa su propio guion con la rúbrica del crítico) y `submit_story_memory` (la memoria de la historia la entrega la IA con el aspecto verificado) y 49 con `plan_scene_motion` (el plan de movimiento por escena: qué se mueve, cómo y por qué según la historia, que `submit_scene_art` mide contra las pistas del dibujo con el motor animado) y 48 con `approve_visual_sample` (el máximo de imágenes por video sube a 200, el guion ya no se limita a 8000 caracteres, y `create_project.work_detail` low, medium o high fija cuánto se detalla una obra existente; `create_project.visual_tier` standard o cinematic abre el nivel cinematográfico de la skill `ferimenty-cine`: filtros acotados, patrones, mezcla de capas y escenas de hasta 400 KB) (la persona aprueba la muestra de personajes antes del lote y del ensamblado en temas reales) (la IA grande entrega la escena completa, a lienzo entero y con grupos que el motor anima, sin plantillas ni biblioteca), el punto de partida («hazme un video de X»): una propuesta completa y una sola pregunta, sin interrogar decisión por decisión ([IA-EXTERNA-ILUSTRACION](../../docs/contratos/IA-EXTERNA-ILUSTRACION.md)). `create_project` exige `decisions` (`confirmed_by_user` o `delegated_by_user`): la IA debe preguntar antes a la persona. Todas llevan anotaciones MCP; las 14 de solo lectura son `get_illustration_tasks`, `get_job`, `get_project_status`, `get_scene_preview`, `get_scene_prompt`, `get_style_reference`, `get_video_options`, `get_voice_engine`, `list_projects`, `list_scene_templates`, `list_scenes`, `list_voices`, `read_script` y `validate_scene`.

| Grupo | Herramientas |
| --- | --- |
| Proyecto | `create_project`, `list_projects`, `get_project_status`, `reopen_from`, `delete_project` (exige confirmación explícita del usuario) |
| Trabajos | `run_stage`, `run_all`, `get_job`, `cancel_job` |
| Guion | `write_script`, `read_script`, `approve_script`, `define_beats` |
| Escenas | `list_scenes`, `list_scene_templates`, `submit_scene_spec`, `validate_scene`, `capture_scene_png`, `get_scene_preview`, `regenerate_scene` |
| Editor por escena (v9) | `get_scene_prompt`, `edit_scene_prompt`, `edit_scene_narration`, `set_scene_voice`, `redo_scene`, `revert_scene_image` |
| Ilustración con IA externa | `get_illustration_tasks`, `submit_scene_illustration`, `mark_scenes`, `get_style_reference` |
| Voz | `list_voices`, `generate_voice`, `get_voice_engine` (v14), `forget_voice` (v14, exige `confirm: true`) |
| Video | `assemble_video`, `export_project` |

Además hay 7 prompts (`make_story_video`, `small_model_mode`, `write_script_for`, `plan_beats_for`, `design_scene`, `fix_scene`, `review_video`), 14 plantillas de recurso `ferimenty://projects/{project_id}/...` (proyecto, `script`, `beats`, `video`, `words` y, por escena, `spec`, `png`, `brief`, `report` y sus variantes `after-*` y `png/2`) y 38 recursos estáticos del playbook con un directorio de datos vacío. Para comprobar la cifra con el binario construido:

```sh
printf '%s\n' '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"x","version":"1"}}}' '{"jsonrpc":"2.0","method":"notifications/initialized"}' '{"jsonrpc":"2.0","id":2,"method":"tools/list"}' \
  | target/debug/ferimenty mcp --profile fake --data-dir "$(mktemp -d)" | tail -1 \
  | python3 -c 'import json,sys; print(len(json.load(sys.stdin)["result"]["tools"]))'
cargo test -j2 --locked -p ferimenty-adapter-mcp closed_list_of_32_tools
```

### La réplica de voz no se ofrece por MCP

Subir una muestra y crear una voz propia (`POST /api/voces/propias`) solo ocurre desde la interfaz, porque la atestación de consentimiento la debe hacer una persona y no un agente. Por MCP un cliente puede ver el estado del motor (`get_voice_engine`), listar voces (`list_voices` añade `kind`, `quality`, `gender` y `requires_model`), usar una voz propia ya creada (`generate_voice`, `set_scene_voice`) y borrarla con confirmación (`forget_voice`). La descarga del modelo de 1,99 GB tampoco se lanza por MCP: se hace desde el selector de voz.

## Flujo de trabajo

1. Crea el proyecto y conserva `project_id`. Sigue `next_steps` y consulta `get_project_status` entre etapas.
2. Entrega el guion y revísalo con el usuario antes de `approve_script`. Envía beats con la narración aprobada y consulta `list_scenes` para obtener los identificadores de escena.
3. Genera voz y prepara una escena por vez. `submit_scene_spec` con `level: "full"` aplica autofix, valida el render y guarda el PNG listo para ensamblar. Con `level: "schema"` prepara la captura con `capture_scene_png`. Si recibes `isError: true`, corrige el campo que señala `path` usando `hint` y `fix` cuando estén presentes.
4. Ensambla el video. Cuando una herramienta devuelve `job_id`, consulta `get_job` hasta que el trabajo termine. Lee el recurso `ferimenty://projects/{project_id}/video` o copia los archivos a una carpeta nueva de `data/exports/` con `export_project`.

Al crear un proyecto, `target_beats` pide una cantidad EXACTA de escenas (de 3 a 60; por defecto 20), `rhythm_seconds` (de 1,5 a 30) pide una imagen cada tantos segundos (N = duración / segundos) y `auto_scenes: true` deja que el segmentador elija entre un mínimo y un máximo; los tres son excluyentes ([contrato v15](../../docs/contratos/CAMBIO-15.md)). `effort` (`low`, `medium` o `high`; por defecto `low`) fija el esfuerzo del guion cuando Ferimenty lo genera con `run_stage` o `run_all`: `medium` y `high` requieren un perfil con modelo de razonamiento. `script_mode` (`fast`/`thinking`) queda como alias heredado (`fast` = `low`, `thinking` = `medium`) y se ignora si se envía `effort`. `read_script` devuelve además `memory` (memoria enriquecida con `memory_schema: 2`) y `memory_stale`; `run_stage` con `stage: "script"` y `memory_only: true` vuelve a extraerla sin cambiar el texto. El campo no interviene en `write_script`, que guarda el contenido enviado por el cliente. [Detalles del modo de guion](../../docs/contratos/CAMBIO-4.md).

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

`ferimenty connect` detecta Codex, Claude Code y Claude Desktop y registra a Ferimenty como servidor MCP por stdio.

- `ferimenty connect --dry-run` muestra qué haría sin escribir nada.
- `ferimenty connect` configura las que detecte; `--client codex|claude-code|claude-desktop` elige una.
- `--profile` (por defecto `dev-mac`) y `--data-dir` fijan el perfil y la carpeta de datos del servidor.
- Es idempotente. Hace copia de seguridad (`*.bak-ferimenty`) antes de tocar un archivo y conserva el resto de la configuración. Si ya hay un `ferimenty` distinto no lo pisa sin `--force`.
- Codex: edita `~/.codex/config.toml`. Claude Desktop: su JSON. Claude Code: ejecuta `claude mcp add --scope user`, porque su `~/.claude.json` está vivo y no se edita a mano.
- Reinicia la aplicación después. El servidor usa stdio, sin red.
