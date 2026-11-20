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

Reinicia el cliente y selecciona `make_story_video` o `small_model_mode`. `ferimenty mcp` es equivalente a `ferimenty mcp-stdio`. Stdio reserva la salida estándar para MCP. Los errores de arranque aparecen por stderr.

El perfil `fake` completa el flujo con adaptadores deterministas y genera archivos de prueba. Para trabajar con voz y video reales, usa un perfil con TTS, Chromium y ffmpeg configurados. `dev-mac` usa `say` como TTS y deja Ollama disponible para las herramientas de generación de Ferimenty. El flujo que envía sus propios guiones, beats y escenas usa `write_script`, `define_beats` y `submit_scene_spec`.

## Flujo de trabajo

1. Crea el proyecto y conserva `project_id`. Sigue `next_steps` y consulta `get_project_status` entre etapas.
2. Entrega el guion y revísalo con el usuario antes de `approve_script`. Envía beats con la narración aprobada y consulta `list_scenes` para obtener los identificadores de escena.
3. Genera voz y prepara una escena por vez. `submit_scene_spec` con `level: "full"` aplica autofix, valida el render y guarda el PNG listo para ensamblar. Con `level: "schema"` prepara la captura con `capture_scene_png`. Si recibes `isError: true`, corrige el campo que señala `path` usando `hint` y `fix` cuando estén presentes.
4. Ensambla el video. Cuando una herramienta devuelve `job_id`, consulta `get_job` hasta que el trabajo termine. Lee el recurso `ferimenty://projects/{project_id}/video` o copia los archivos a una carpeta nueva de `data/exports/` con `export_project`.

Al crear un proyecto, `target_beats` permite solicitar entre 8 y 60 escenas. El valor de la configuración por defecto es 20. `effort` (`low`, `medium` o `high`; por defecto `low`) fija el esfuerzo del guion cuando Ferimenty lo genera con `run_stage` o `run_all`: `medium` y `high` requieren un perfil con modelo de razonamiento. `script_mode` (`fast`/`thinking`) queda como alias heredado (`fast` = `low`, `thinking` = `medium`) y se ignora si se envía `effort`. `read_script` devuelve además `memory` (memoria enriquecida con `memory_schema: 2`) y `memory_stale`; `run_stage` con `stage: "script"` y `memory_only: true` vuelve a extraerla sin cambiar el texto. El campo no interviene en `write_script`, que guarda el contenido enviado por el cliente. [Detalles del modo de guion](../../docs/contratos/CAMBIO-4.md).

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

La prueba moderna usa `server/discover` y metadatos por petición de MCP 2026-07-28. La prueba `--legacy` usa `initialize` de MCP 2025-11-25. El flujo manual verifica una spec rechazada, una corrección, la vista previa y el ensamble. El segundo proyecto comprueba el pipeline automático con el mismo caso que el smoke HTTP de Ferimenty.

El smoke opcional `scripts/e2e.sh --profile real --mcp` usa Ollama como cliente y los adaptadores reales de Mac. Arranca un proyecto nuevo y verifica el MP4 y los recursos. Consulta el [procedimiento y su alcance](../../docs/15-verificacion-medios.md#proyecto-nuevo-conducido-por-ollama-vía-mcp).
