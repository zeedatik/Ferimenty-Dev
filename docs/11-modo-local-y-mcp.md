# 11 - Modo local y servidor MCP (Ferimenty en dos formas de uso)

Estado: propuesta de diseño (fase 3). Los fragmentos son firmas y esquemas ilustrativos. Actualización 2026-11-25 (contrato v14): el núcleo local ya implementa el modo local y un servidor MCP de **32 herramientas** (stdio y HTTP en loopback; eran 24 el 2026-11-18, 30 con el editor por escena y 32 con el motor de voz; lista y comprobación en la [guía MCP](../deploy/mcp/README.md#herramientas-37)); lo implementado y verificado se describe en [14](14-plan-construccion-nucleo.md), la [guía MCP](../deploy/mcp/README.md) y [continuidad](continuidad.md). Sin verificar: autoría completa de guion y escenas por un cliente MCP real y Claude Desktop real. En este modo la calidad de las escenas depende de la IA conectada. El TLS local descrito aquí sigue pendiente (el listener actual es HTTP en loopback). El modo «LLM anfitrión» (el LLM externo ejecuta los roles internos por una cola de tareas) solo está diseñado: [MCP-LLM-ANFITRION](contratos/MCP-LLM-ANFITRION.md). Las secciones 2 a 16 describen el **diseño original**; donde difieren del código vigente, los avisos «Estado vigente» de 2.2 y 5.1 dicen cuál es la realidad.

Documentos relacionados: 01 (dominio heredado), 02 (playbook y spec de escena), 03 (modelos y VPS), 04 (arquitectura hexagonal, puertos, hitos M0-M10), 05 (modelo Mongo), 06 (seguridad), 07 (front), 08 (benchmarks). Este documento **no modifica** a los anteriores; indica qué cambia y propone hitos adicionales (sección 14).

## 0. Resumen ejecutivo

- Ferimenty tendrá **dos formas de uso** sobre el **mismo dominio y los mismos casos de uso**:
  - **Web** (plan actual): usuarios con cuenta, LLM de guion y de código integrados en el VPS, cola Mongo, cuotas, pago.
  - **Local**: el usuario instala un binario (o `docker compose`), conecta **su** LLM (local o por API) mediante **MCP**, y ese LLM conduce el pipeline llamando herramientas. Ferimenty pone lo que el LLM no tiene: validación, sanitizado, captura PNG determinista, voz clonada local, ensamblado ffmpeg, estado e invalidación.
- Encaje hexagonal: el servidor MCP es **un adaptador de entrada más**, hermano de `adapter-http`. Comparte los traits entrantes (`ProjectService`, `PipelineService`) y la lógica del compilador/validador/capturador. No hay un segundo dominio.
- La gran diferencia de modelo: en web el LLM es un **puerto de salida** (`LlmBackend`, Ferimenty llama al LLM); en local el LLM es un **actor externo** que llama a Ferimenty (puerto de entrada). Por eso en local los puertos `ScriptWriter`, `CodeGenerator`, etc. no se usan para generar: el LLM externo entrega guion y specs, y Ferimenty los valida y ejecuta.
- El **playbook (doc 02) es el mentor del LLM conectado**: se publica como *recursos* y *prompts* MCP versionados, más herramientas que devuelven errores de validación **accionables** (el bucle de autocorrección del doc 02 §6.5, pero conducido por el LLM externo).
- Persistencia local: **SQLite embebido + archivos** detrás de los mismos puertos de repositorio (sección 4). Mongo se mantiene en web.
- Transporte: **stdio** por defecto (no es red); **HTTP streamable con TLS** (regla del dueño: toda comunicación por red es HTTPS) para clientes remotos o contenedores.
- Seguridad: el LLM conectado es **no confiable** (puede ser un modelo pequeño, o estar inyectado por el contenido que lee). Todo lo que envía pasa por el mismo validador/sanitizador y el mismo sandbox de render del doc 06.

## 1. Estado del estándar y del SDK (verificado el 2026-11-17)

Hechos comprobados en la documentación oficial (changelog de MCP y docs.rs). Todo lo marcado "verificar" debe revalidarse al iniciar el hito L0, porque el estándar cambia rápido.

| Tema | Estado actual | Consecuencia para Ferimenty |
|---|---|---|
| Revisión vigente | **2026-07-28** (sustituye a 2025-11-25) | Apuntar a esta revisión y negociar hacia atrás con clientes que aún hablen 2025-11-25 |
| Transportes | **stdio** y **Streamable HTTP**. HTTP+SSE antiguo, **deprecado** | No implementar HTTP+SSE |
| Sin sesiones | Se elimina `Mcp-Session-Id` y el `initialize`; cada petición lleva versión y capacidades en `_meta`; existe `server/discover` | El servidor debe ser **sin estado de conexión**: el estado vive en el proyecto, no en la sesión. Encaja con Ferimenty (el estado ya es del proyecto, doc 04 §3) |
| Estado entre llamadas | "Handles" emitidos por el servidor como argumentos normales de herramientas | `project_id`, `scene_id`, `job_id` son handles explícitos en todas las herramientas |
| Streamable HTTP | Cabeceras `Mcp-Method` y `Mcp-Name` obligatorias en POST; sin reanudación por `Last-Event-ID`: un stream roto pierde la petición en vuelo y el cliente la reemite | Las herramientas largas **no** deben depender de mantener un stream abierto: devolver un `job_id` y consultar |
| Tareas | Salen del núcleo a la extensión oficial `io.modelcontextprotocol/tasks` (polling con `tasks/get`, `tasks/update`; sin `tasks/list`) | Usar la extensión para etapas largas (voz, ensamblado) **como mejora opcional**; la base es el patrón `job_id` + `get_job`, que funciona con cualquier cliente |
| Peticiones multi-ronda (MRTR) | Sustituyen a `elicitation/create`, `sampling/createMessage` y `roots/list` iniciados por el servidor: el servidor responde `input_required` y el cliente reintenta con `inputResponses` | La confirmación humana se modela con MRTR cuando el cliente lo soporta, y con un patrón explícito **propuesta + confirmación** que funciona en cualquier cliente (sección 7.3) |
| Obsoletos | Roots, Sampling, Logging y Dynamic Client Registration en ventana de deprecación (>= 12 meses) | **No** usar *sampling* (Ferimenty no pide completar al LLM del cliente); rutas por parámetros/recursos, no por *roots*; logs por stderr/OpenTelemetry |
| Esquemas | `inputSchema`/`outputSchema` aceptan JSON Schema 2020-12; `structuredContent` libre | Reutilizar **el mismo** `scene.schema.json` del doc 02 como esquema de entrada de herramientas |
| Caché | `tools/list`, `prompts/list`, `resources/list`, `resources/read` llevan `ttlMs` y `cacheScope`; orden determinista | Playbook estable = `ttlMs` largo; orden determinista ayuda a la caché de prompt del LLM |
| Autorización HTTP | OAuth 2.1; preferencia por *Client ID Metadata Documents* sobre registro dinámico | En local: token de portador local (sección 6.3); OAuth solo si se expone a más usuarios |
| SDK Rust oficial | **`rmcp`** (repositorio `modelcontextprotocol/rust-sdk`); serie 3.x estable (3.0.1 vista), README alineado con la revisión 2026-07-28 | Candidato principal. Macros `#[tool]`, `#[tool_router]`, `#[tool_handler]`; salida estructurada con `Json<T>` (genera `outputSchema`); *feature* `transport-streamable-http-server` y servicio `StreamableHttpService` (se monta sobre axum, ya usado en el backend) |
| Alternativas | `rust-mcp-sdk` (no oficial, 2025-11-25), `mcpkit` | Solo respaldo si `rmcp` bloquea; el adaptador MCP es fino, cambiar de SDK es barato por la hexagonal |

Riesgo de versión: un tercero afirma que `rmcp` anuncia una versión de protocolo antigua; el README 3.0.x indica la revisión 2026-07-28. **Verificar** en L0 con un cliente real (Claude Desktop/Code, MCP Inspector) qué versión se negocia, y fijar la versión de `rmcp` en `Cargo.lock`.

Fuentes consultadas: [Changelog MCP 2026-07-28](https://modelcontextprotocol.io/specification/2026-07-28/changelog), [rmcp en docs.rs](https://docs.rs/crate/rmcp/3.0.1/source/README.md), [rust-sdk](https://github.com/modelcontextprotocol/rust-sdk).

## 2. Cómo encaja en el hexágono

### 2.1 Principio

MCP es un **protocolo de entrada** (un cliente invoca acciones sobre Ferimenty). Por tanto entra como `adapter-mcp`, un crate nuevo al lado de `adapter-http` (doc 04 §2.1). Cumple las reglas de dependencia existentes: depende de `ports` (traits entrantes), `domain` y `contract`; **nunca** de `app` ni de otro adaptador.

### 2.2 Crates nuevos o cambiados

> **Estado vigente (2026-11-25).** El workspace real no tiene `ferimenty-adapter-storage`, `ferimenty-app-local`, `ferimenty-local` ni `contract`: el almacén de archivos es `ferimenty-adapter-fs`, los casos de uso están en `ferimenty-app` y el binario único es `ferimenty` (`serve`, `mcp`, `run`, `version`). Tabla real de crates y aristas permitidas: [14 §1.1](14-plan-construccion-nucleo.md#11-crates-propósito-y-dependencias-permitidas); diagrama con los puertos y adaptadores de hoy: [README de docs](README.md#arquitectura-hexagonal-puertos-y-adaptadores).

| Crate | Capa | Papel | Nota |
|---|---|---|---|
| `ferimenty-adapter-mcp` | Entrada | Servidor MCP (herramientas, recursos, prompts) con `rmcp`. Traduce llamadas a casos de uso y errores de dominio a errores/resultados MCP | Transportes stdio y HTTP streamable detrás de *features* |
| `ferimenty-adapter-sqlite` | Salida | `ProjectRepository`, `UserRepository` (usuario único), `JobQueue`, `EventStore`, `UsageStore` sobre SQLite | Misma suite de conformidad de `ferimenty-testkit` (doc 04 §9) |
| `ferimenty-adapter-storage` (`fs`) | Salida | Ya existe; en local apunta a un directorio de datos del usuario | Sin cambios de contrato |
| `ferimenty-app-local` (opcional) | Aplicación | Coordinador **monolítico** en proceso: cola en memoria/SQLite, workers `inproc` | Reutiliza `JobSource` `inproc` (doc 04 §5.1) |
| `ferimenty-local` | Binario | Raíz de composición del modo local: un solo proceso con MCP + (opcional) panel web local + workers en proceso | Equivale a "backend + ai-worker" fusionados |
| `ferimenty-playbook` | Dominio de contenido | Los textos del playbook, plantillas y esquemas versionados, embebidos con `include_dir`/`rust-embed`, **fuente única** para el prompt interno del modo web y para los recursos MCP | Evita duplicar el playbook |

El backend y el worker de IA del modo web **no cambian**. En local se componen en un solo binario porque el hexágono ya permite `JobSource = inproc` y `ArtifactStore = fs`.

### 2.3 Casos de uso compartidos

El adaptador MCP no inventa lógica: cada herramienta es una llamada a un caso de uso ya previsto. Casos de uso a añadir al puerto entrante se marcan con (nuevo); son útiles también para el modo web (p. ej. "validar una spec sin ejecutarla" ya está en `POST /v1/scenes/validate`, doc 04 §2.2).

| Caso de uso (trait entrante) | Web (HTTP/SSE) | Local (MCP) | Quién produce el contenido creativo |
|---|---|---|---|
| `ProjectService::crear / leer / listar / archivar` | si | si | El usuario / el LLM externo |
| `PipelineService::enviar_guion(texto)` (nuevo como entrada directa) | no (web genera guion con `ScriptWriter`) | si | LLM externo |
| `PipelineService::definir_beats(beats)` (nuevo como entrada directa) | no (`BeatPlanner`) | si | LLM externo (la segmentación temporal la sigue haciendo código con `words.json`) |
| `PipelineService::enviar_spec_escena(spec)` (nuevo como entrada directa) | no (`CodeGenerator`) | si | LLM externo |
| `PipelineService::validar_escena` | interno en el bucle | si (explícito) | Código (`ai-domain`) |
| `PipelineService::capturar_escena` | worker | si | Código (Chromium) |
| `PipelineService::generar_voz` | worker `tts` | si | Código (TTS local) |
| `PipelineService::ensamblar` | worker `assemble` | si | Código (ffmpeg) |
| `PipelineService::regenerar_escena` | worker (reroll con LLM) | si, pero el LLM externo reenvía la spec | LLM externo |
| `PipelineService::estado / reabrir_desde` | si | si | Código (invalidación por hash, doc 04 §3.4) |

Idea clave: en web, `app` orquesta *"pedir al LLM, validar, reintentar"*. En local, `app` solo expone *"recibir, validar, devolver diagnóstico"*; el reintento lo decide el LLM externo. Para no duplicar, el bucle de autocorrección determinista de doc 02 §6.5 (correcciones que no necesitan LLM: recortar texto, ajustar tamaño, cambiar a plantilla de respaldo) vive en `ai-domain` y **ambos modos lo usan**.

### 2.4 Diagrama de arquitectura

> **Desactualizado en nombres (2026-11-25).** El diagrama de abajo es el diseño original (`ferimenty-local`, `app-local`, `adapter-storage`, `ai-domain`). El diagrama de los puertos y adaptadores que existen hoy está en el [README de docs](README.md#arquitectura-hexagonal-puertos-y-adaptadores). La sintaxis Mermaid de este documento se comprobó con `@mermaid-js/mermaid-cli` el 2026-11-25.

```mermaid
flowchart LR
    subgraph EXT["Fuera de Ferimenty"]
        BR["Navegador del usuario"]
        CLI1["Cliente MCP<br/>Claude, otro LLM, agente"]
        LLMX["LLM del usuario<br/>local o API"]
    end

    subgraph IN["Adaptadores de entrada"]
        HTTP["adapter-http<br/>REST + SSE (web)"]
        MCP["adapter-mcp<br/>tools, resources, prompts<br/>stdio / HTTP streamable TLS"]
        INT["internal-api<br/>solo web: workers pull"]
    end

    subgraph CORE["Nucleo (compartido)"]
        UC["Puertos de entrada<br/>ProjectService, PipelineService"]
        APP["app: casos de uso"]
        DOM["domain + ai-domain<br/>estados, invalidacion, validador,<br/>sanitizador, compilador spec a HTML,<br/>plan ffmpeg"]
        PO["Puertos de salida"]
        UC --> APP --> DOM
        APP --> PO
    end

    subgraph OUTW["Salida modo web"]
        MG["Mongo"]
        LLMW["LlmBackend: llama.cpp/Ollama<br/>en el VPS"]
        SM["API HTTPS de correo, S3, cola Mongo"]
    end

    subgraph OUTL["Salida modo local"]
        SQ["SQLite + fs"]
        NOLLM["Sin LlmBackend de generacion:<br/>el LLM es externo"]
        TTSL["TTS con voz clonada local"]
    end

    subgraph OUTC["Salida comun"]
        CAP["Chromium sin red<br/>SceneCapturer"]
        FF["ffmpeg<br/>VideoAssembler"]
        TTS["SpeechSynthesizer"]
    end

    BR --> HTTP
    CLI1 --> MCP
    CLI1 -. "API / local" .-> LLMX
    HTTP --> UC
    MCP --> UC
    INT --> UC
    PO --> MG & LLMW & SM
    PO --> SQ & TTSL
    PO --> CAP & FF & TTS
    NOLLM -. "no existe" .- PO
```

Nota: el cliente MCP (por ejemplo Claude Desktop) es quien habla con el LLM; Ferimenty **nunca** ve ni guarda la clave de API del LLM del usuario. Es una ventaja de privacidad y de licencias.

### 2.5 Modo local con LLM integrado (opcional)

Un usuario sin cliente MCP puede querer "un botón" en la app local. Eso es un tercer perfil, reutilizando el modo web: el mismo binario con `LlmBackend` apuntando a Ollama/llama.cpp local o a una API (adaptador `openai-compatible`, nuevo adaptador de salida). No es el foco de este documento; queda como perfil `local-integrado` (hito L7) porque el hexágono lo permite sin cambios de dominio.

## 3. Qué cambia entre web y local

| Aspecto | Web (VPS) | Local (app del usuario) | Cómo se resuelve en el hexágono |
|---|---|---|---|
| Autenticación | Cuentas, Argon2id, A2F, sesiones, CSRF (doc 06 §4.1) | **Un solo usuario implícito.** Sin registro. Protección = quién puede hablar con el proceso: stdio (hereda del proceso padre) o token de portador local en HTTP (§6.3) | `AuthService` con adaptador `single-user` (devuelve siempre el mismo `UsuarioId`); `PasswordHasher`/`TotpService`/`Mailer` no se instancian |
| Autorización por recurso | `owner_id` en cada consulta (doc 06 §4.3) | Misma comprobación, con un único propietario; se conserva por si algún día hay varios perfiles | Sin cambio de dominio |
| Cola de trabajos | Cola en Mongo con leases, prioridades, dead-letter, workers pull remotos (doc 04 §4) | **Cola local simple**: tabla SQLite o canal en memoria; **workers en proceso** (`JobSource = inproc`); un trabajo pesado a la vez (`ResourceGate`) | Mismo puerto `JobQueue`, adaptador `sqlite`/`memory` |
| Almacenamiento | Volumen/`S3`, retención 21/180 días, cuotas de disco | Carpeta del usuario (`~/Ferimenty/` o la que elija); **sin retención automática** (el usuario manda); opción de limpiar caché | `ObjectStore` `fs` con raíz configurable |
| Cuotas | Blandas y duras por usuario (doc 04 §4.6) | **Sin cuotas de negocio.** Solo **límites de seguridad y de recursos** (tamaño de spec, nº de escenas, tiempo de captura, disco libre mínimo) | `UsageStore` adaptador `noop`; límites de seguridad quedan en dominio (no son cuotas) |
| Modelos | Qwen3-4B/8B, Seed-Coder en el VPS, `ModelProfile` con guardas de licencia | **Los elige el usuario** y vive fuera. Ferimenty solo trae TTS, alineación, Chromium y ffmpeg | Sin `LlmBackend` de generación; los `ModelProfile` pasan a ser **perfiles de cliente** (consejos de prompt por capacidad del LLM: modelo pequeño vs. grande) |
| Voz | Muestras con consentimiento registrado, hasta 3 voces/usuario (05 §3.10) | Voz clonada **100 % local**; consentimiento declarado una vez en la instalación (texto versionado); la muestra no sale del equipo | Mismo `SpeechSynthesizer`; el registro de consentimiento se guarda localmente con la misma regla que en web: marca de tiempo, versión del texto y hash de la muestra, **sin IP** |
| Edad | Registro solo 18+ con casilla `mayoria_declarada` (doc 09 §5; 06 EDAD-01) | No hay registro ni cuenta; la **misma política 18+** se declara en el texto de instalación/consentimiento (versionado): el usuario declara tener 18 años o más y que el titular de cualquier voz clonada es mayor de edad; no se guarda fecha de nacimiento | `register_voice` exige `consent.accepted = true` con `text_version` que incluye ambas declaraciones |
| Base de datos | MongoDB (replica set de un nodo) | **SQLite + archivos** (sección 4) | Mismos puertos `*Repository` |
| Correo | API HTTPS con Resend primario y respaldo (código de acceso, verificación, recuperación; doc 10 §4) | No hay correo; "video listo" lo recibe el LLM como estado de la tarea y/o aviso del SO | `Mailer` adaptador `noop`/`log` |
| Admin | Rol admin oculto (doc 06 §4.2) | No hay admin | No se compila el adaptador |
| Red | Proxy público, TLS, rate limit | **Nada expuesto por defecto** (stdio). HTTP solo a `127.0.0.1` con TLS y token | Adaptador `mcp` con transportes por configuración |
| Observabilidad | Métricas, alertas, auditoría | Registro local rotativo; telemetría **desactivada** y nunca por defecto | `tracing` a archivo |
| Actualizaciones | Despliegue propio | Auto-aviso de versión (opcional, desactivado por defecto) y descarga firmada | Fuera del hexágono |
| Pago | Planes, cuotas por plan | Gratis (ver §12) | Fuera del dominio |

Regla de oro: **lo que es política de negocio (cuotas, planes, cuentas) se queda en adaptadores y configuración, no en el dominio**. Si hoy hay una cuota dentro de `domain`, hay que moverla a un puerto `QuotaPolicy` antes de L1; en local su adaptador es "sin límites de negocio".

## 4. Persistencia local: SQLite + archivos frente a mantener Mongo

### 4.1 Opciones

| Opción | Pros | Contras |
|---|---|---|
| A. Seguir con **MongoDB** también en local (docker compose) | Un solo adaptador; mismo comportamiento que web | Obliga a instalar Docker + Mongo (réplica set de un nodo) para una app personal; binario único imposible; ~500 MB de RAM extra; licencia SSPL del servidor (los usuarios deben aceptarla; el binario de Ferimenty no la hereda, pero es fricción); arranque lento; **mala experiencia portátil Mac/Linux/Windows** |
| B. **SQLite** (+ archivos para artefactos) | Una sola biblioteca enlazada en el binario; sin servicio que administrar; un archivo (`ferimenty.db`) fácil de copiar y respaldar; transacciones ACID; WAL para lectura/escritura concurrente; dominio público; funciona igual en las tres plataformas | Hay que escribir y mantener un segundo adaptador; modelar documentos anidados (guion, nodos, escenas) en tablas o en columnas JSON; sin *change streams* |
| C. Solo **archivos JSON** por proyecto | Máxima transparencia, fácil de editar a mano, git-friendly | Sin transacciones; carreras de escritura entre el LLM y un panel; consultas y orden de escenas a mano; corrupción ante cortes |
| D. Base embebida pura Rust (`redb`, `sled`) | Sin C | Menos herramientas de inspección y migración; el equipo y los usuarios conocen SQLite |

### 4.2 Recomendación: opción B, con diseño mixto (SQLite + archivos)

- **SQLite** (vía `rusqlite` con SQLite incluido en el binario, *feature* `bundled`; o `sqlx` si se prefiere asíncrono) para metadatos: proyectos, hitos, `StageRun`, nodos y escenas, jobs, eventos, consentimiento de voz.
- **Documentos del dominio como JSON en columnas** (`script`, `storyboard`, `beats`) con `version` optimista: reproduce el modelo "una colección por agregado" de doc 05 con `UPDATE ... WHERE version = ?`. Así el mapeo desde Mongo es casi 1:1 y el dominio no se entera.
- **Artefactos binarios** (PNG, WAV, MP4) como archivos bajo `proyectos/<id>/...`, **direccionados por hash** (igual que `ArtifactStore`, doc 04 §5.1). SQLite guarda ruta relativa + hash.
- **Exportación legible**: comando/herramienta `export_project` que escribe `script.json`, `beats.json`, `storyboard.json`, PNG y MP4 (los entregables del doc 02) en una carpeta plana. Esto da la transparencia de la opción C sin sus riesgos.
- **Eventos**: sin *change streams*; el `EventStore` en SQLite es una tabla con `seq` autoincremental y el adaptador MCP/HTTP hace *polling* corto (o `tokio::sync::broadcast` dentro del proceso). El doc 04 §11 ya documenta el sondeo como plan B.

### 4.3 Por qué no mantener Mongo en local

1. **Distribución**: el objetivo es "descargar y ejecutar" en Mac/Linux/Windows. Mongo lo rompe (servicio externo, Docker obligatorio, réplica set).
2. **Coste desproporcionado**: un usuario, decenas de proyectos, cero concurrencia real; SQLite sobra y es más rápido en ese perfil.
3. **Licencia y soporte**: SSPL del servidor es fricción para un producto instalable; SQLite no tiene condiciones.
4. **Fiabilidad ante cortes** de una app de escritorio: un solo archivo con WAL se recupera solo.
5. El hexágono existe para esto: `ProjectRepository` y `JobQueue` ya son puertos con adaptador `memory` para pruebas (doc 04 §5.2). El coste real es **un adaptador más** y asegurar equivalencia.

### 4.4 Cómo se garantiza que dos adaptadores se comportan igual

- La suite de **conformidad de puertos** de `ferimenty-testkit` (doc 04 §9) se ejecuta contra `memory`, `mongo` y `sqlite`. Si un adaptador no pasa, no entra.
- Se prohíben en el dominio funciones que dependan de un motor (agregaciones de Mongo, `$inc` atómicos con semántica particular): se expresan como operaciones del puerto.
- Migraciones propias del adaptador sqlite (`PRAGMA user_version`); sin compartir el esquema con Mongo, solo el contrato del puerto.
- **Portabilidad web <-> local**: `export_project` / `import_project` en un formato común (carpeta o `.ferimenty.zip` con el `contract` versionado) permite empezar en local y subir a la web, o bajar un proyecto web. Es una ventaja comercial (sección 12).

### 4.5 Alternativa conservadora

Si el equipo prefiere no escribir el adaptador SQLite en el primer corte, existe un **modo compose con Mongo** (perfil `local-compose`) que reutiliza todo. Se ofrece como segunda vía de distribución, no como principal (sección 10).

## 5. Catálogo MCP

Convenciones comunes (todas las herramientas):

- Nombres en `snake_case`, prefijo `fer_` solo si el cliente mezcla servidores (se sugiere el namespace del servidor `ferimenty`, por lo que los nombres quedan cortos).
- **Sin estado de conexión**: todo referencia `project_id` (UUID) y, si aplica, `scene_id`/`job_id`. `project_id` se devuelve en `create_project` y en `list_projects`.
- Entrada validada con JSON Schema 2020-12 (`additionalProperties: false`); salida con `structuredContent` conforme a `outputSchema` **y** un resumen de texto corto en `content` (para clientes antiguos).
- **Errores accionables**: los fallos de validación **no** son errores de protocolo, sino resultados con `isError: true` y un cuerpo estructurado (`ok:false`, `errors[]` con `code`, `path`, `message`, `hint`, `fix` sugerido). El LLM aprende del diagnóstico; esto sustituye al "feedback" de la autocorrección del doc 02 §6.5.
- Toda escritura devuelve `state_version` (la `version` optimista del proyecto). Las herramientas de escritura aceptan `expected_version` opcional; si no coincide devuelven `conflict` (protege cuando el usuario edita en el panel a la vez).
- Tareas largas: devuelven `{job_id, status:"queued"}` y se consultan con `get_job` (o con la extensión de tareas si el cliente la anuncia).
- *Annotations* de herramienta (`readOnlyHint`, `destructiveHint`, `idempotentHint`, `openWorldHint:false`) rellenadas siempre; el cliente puede basar la confirmación humana en ellas, pero **Ferimenty no depende de eso** (sección 7).

### 5.1 Herramientas

> **Estado vigente (2026-11-25, contrato v14).** El catálogo implementado tiene 32 herramientas ([guía MCP](../deploy/mcp/README.md#herramientas-37)) y difiere de las tablas siguientes, que son el diseño original. **Diseñadas y no implementadas:** `archive_project`, `propose_beats_skeleton` (la segmentación la hace `run_stage` con `stage: "segment"`), `submit_scene_svg_fragment`, `delete_scene_override`, `register_voice` y `get_voice_info`. **Implementadas y ausentes de las tablas:** `run_stage`, `run_all`, el editor por escena de v9 (`get_scene_prompt`, `edit_scene_prompt`, `edit_scene_narration`, `set_scene_voice`, `redo_scene`, `revert_scene_image`) y `get_voice_engine` y `forget_voice` de v14. `register_voice` no existe por decisión: subir una muestra exige que una persona haga la atestación de consentimiento, y eso solo ocurre desde la interfaz ([voz-clonacion-diseno](voz-clonacion-diseno.md), [CAMBIO-14](contratos/CAMBIO-14.md)). `create_project` acepta además `effort`, `scene_authoring`, `render_engine`, `aspect`, `resolution` y `subtitles`. `list_voices` devuelve `kind` (por ejemplo `builtin` o `sample`), `quality`, `gender` y `requires_model`.

#### Proyecto y estado

| Herramienta | Entrada | Salida | Marcas |
|---|---|---|---|
| `create_project` | `{title, topic?, genre?, tone?, target_seconds (30-180), aspect ("9:16"|"16:9"), style_preset (default "simple-eficaz"), language (default "es")}` | `{project_id, state, state_version, next_steps[]}` | idempotente con `client_request_id` opcional |
| `list_projects` | `{limit?, cursor?}` | `{projects:[{project_id,title,milestone,updated_at}], next_cursor?}` | solo lectura |
| `get_project_status` | `{project_id}` | `{milestone, state_version, stages:[{stage,status,stale,last_run}], scenes:[{scene_id,status,stale,errors_count}], voice:{status,duration_s?}, video:{status}, next_steps[]}` | solo lectura. **`next_steps` es la guía de orden de trabajo** |
| `archive_project` / `delete_project` | `{project_id, confirm_token}` | `{ok}` | destructivas; ver confirmación en §7.3 |
| `reopen_from` | `{project_id, stage ("script"|"voice"|"beats"|"scenes"|"assemble"), confirm_token?}` | `{invalidated:[...], milestone}` | efecto: marca obsoleto (no borra), doc 04 §3.2 |

#### Guion (E1)

| Herramienta | Entrada | Salida |
|---|---|---|
| `write_script` | `{project_id, paragraphs:[{id?, text (<=400 car.), emotion ("neutral"|"tension"|"humor"|"revelation"|"calm"), phase ("gancho"|"concepto"|"mecanismo"|"ejemplo"|"peligro"|"cierre"), emphasis?:[string]}], expected_version?}` | `{ok, script_version, report:{words, est_seconds, errors[], warnings[]}, state_version}` |
| `read_script` | `{project_id, version?}` | `{script_version, paragraphs[], approved:boolean}` |
| `approve_script` | `{project_id, script_version}` | `{milestone:"GUION_APROBADO"}` (hito humano en web; en local lo hace el LLM o el usuario según política de §7.3) |

`write_script` aplica el checklist de E1 (doc 02): ~150-170 palabras/min, oraciones <= 18 palabras, ningún párrafo > 35 palabras, gancho en el primer párrafo. Los incumplimientos son `errors`/`warnings` con `hint`.

#### Momentos clave (E2)

| Herramienta | Entrada | Salida |
|---|---|---|
| `propose_beats_skeleton` | `{project_id}` | Segmentación **determinista** en código a partir de `words.json` (requiere voz): `{beats:[{beat_id, para_ids, t_start, t_end, text}]}`. El LLM solo clasifica |
| `define_beats` | `{project_id, beats:[{beat_id, concept (<=8 palabras), type ("title"|"solo"|"duo"|"prop"|"compare"|"thought"|"alert"|"stat"|"quote"|"list"|"cta"), emotion, phase, key_words?:[string]}], expected_version?}` | `{ok, report:{errors[], warnings[]}, beats_version}` |

Los tiempos **no** los pone el LLM: `define_beats` solo acepta `concept/type/...` sobre los `beat_id` generados por código (doc 02 E2: "la segmentación temporal la hace código"). Si aún no hay voz, `propose_beats_skeleton` devuelve error `voice_required` con el siguiente paso. (El orden voz-antes-de-escenas del doc 02 frente a 04 sigue pendiente en el README; en local se adopta voz primero, que es lo que exige E2.)

#### Escenas (E3-E6)

| Herramienta | Entrada | Salida |
|---|---|---|
| `list_scene_templates` | `{style_preset?}` | `{templates:[{id, for_types[], slots:[{name,max_chars,...}], limits}]}` (extracto del catálogo del doc 02 §2) |
| `submit_scene_spec` | `{project_id, scene_id, spec: SceneSpec (doc 02 §6.2), expected_version?}` | `{ok, validation:{stage:"schema"|"sanitize"|"dom"|"pixels", errors[], warnings[]}, spec_hash, auto_fixes_applied[]}` |
| `submit_scene_svg_fragment` | `{project_id, scene_id, slot_id, svg (<=16 KB)}` | `{ok, sanitized:boolean, rejected:[{rule,path}], preview_hash}` (nivel 2 del doc 02 §6.3; pasa REN-06/REN-07) |
| `validate_scene` | `{project_id, scene_id, level ("schema"|"full")}` | Igual que la validación de `submit_scene_spec`; `full` abre Chromium sin red (DOM + píxeles) |
| `capture_scene_png` | `{project_id, scene_id, scale (1|2)}` | `{ok, png_resource: "ferimenty://projects/{id}/scenes/{sid}/png", width, height, sha256, metrics, job_id?}` |
| `get_scene_preview` | `{project_id, scene_id, max_px (<=768)}` | Devuelve la imagen como contenido `image` (base64 reducido) para que un LLM multimodal **vea** la escena y se autocorrija. Útil, pero opcional |
| `regenerate_scene` | `{project_id, scene_id, mode ("reroll_template"|"apply_spec"), spec?}` | `{ok, ...}`; en local, `reroll_template` significa **cambiar a plantilla semilla de respaldo** (código), nunca invoca un LLM; `apply_spec` sustituye la spec y re-valida/captura |
| `list_scenes` | `{project_id}` | `[{scene_id, beat_id, status, stale, spec_hash, png_hash?}]` |
| `delete_scene_override` | `{project_id, scene_id}` | vuelve a la plantilla semilla |

Detalle del flujo por escena (el "bucle de autocorrección" conducido por el LLM): `submit_scene_spec` ejecuta esquema + sanitizado + **correcciones deterministas** (recortar a límites, ajustar tamaño); si aún hay errores devuelve diagnóstico con `fix` propuesto; el LLM reenvía. Tras `valid`, `capture_scene_png` valida DOM/píxeles; la legibilidad a 576x1024 y el contraste (doc 02 §7) se informan como `metrics`.

Límite de reintentos por escena: máximo configurable (por defecto 6 envíos); al agotarse, `submit_scene_spec` responde `needs_fallback` y ofrece `regenerate_scene(mode="reroll_template")`. Esto replica "escena de respaldo por plantilla" (doc 04 §3.1).

#### Voz y subtítulos (EV)

| Herramienta | Entrada | Salida |
|---|---|---|
| `list_voices` | `{}` | `[{voice_id, name, kind:"builtin"|"cloned", language}]` |
| `register_voice` | `{name, sample_path, consent:{accepted:true, text_version}}` | `{voice_id}`. `sample_path` relativa al **directorio de importación** (§7.4); decodifica y recodifica en proceso aislado (VOZ-02/03) |
| `generate_voice` | `{project_id, voice_id, speed?:0.9-1.15}` | `{job_id}`; al terminar: `voz.wav`, `words.json` (alineación en cascada, doc 04), `report:{coverage, duration_s}` |
| `get_voice_info` | `{project_id}` | `{duration_s, words_covered_pct, resource:"ferimenty://projects/{id}/voice"}` |

La voz clonada **no es descargable como modelo ni exportable** (VOZ-04); solo se exporta el audio generado.

#### Ensamblado (E7)

| Herramienta | Entrada | Salida |
|---|---|---|
| `assemble_video` | `{project_id, music_path?, subtitles ("karaoke"|"none"), crf?}` | `{job_id}`; resultado: `{mp4_resource, duration_s, report:{audio_present, words_in_subtitles_pct, black_frames}}` |
| `get_job` | `{job_id}` | `{status ("queued"|"running"|"succeeded"|"failed"|"cancelled"), progress:{stage, pct, message}, result?, error?}` |
| `cancel_job` | `{job_id}` | `{ok}` |
| `export_project` | `{project_id, dest_subdir, include ("png"|"mp4"|"all")}` | `{path}` (solo dentro del directorio de exportación, §7.4) |

### 5.2 Recursos (lectura, direccionables por URI)

| URI | Contenido | `ttlMs`/`cacheScope` |
|---|---|---|
| `ferimenty://playbook/index` | Índice del playbook y orden recomendado | largo / public |
| `ferimenty://playbook/{stage}` (`e0` ... `e7`) | Reglas, entradas, salidas y checklist de la etapa (doc 02 §4) | largo / public |
| `ferimenty://playbook/anti-patterns` | Anti-patrones prohibidos por nombre (doc 02 §7) | largo / public |
| `ferimenty://schemas/scene` | `scene.schema.json` (JSON Schema) | largo / public |
| `ferimenty://schemas/script`, `.../beats` | Esquemas | largo / public |
| `ferimenty://templates/{id}` | Ficha de plantilla: slots, límites, ejemplo de spec válida y de spec inválida con su error | largo / public |
| `ferimenty://styles/{preset}` | Tokens del preset (paleta, tipografía, fases) | largo / public |
| `ferimenty://fonts/available` | Lista cerrada de fuentes (doc 02 §3.4) | largo / public |
| `ferimenty://examples/scene/{type}` | Specs semilla correctas por tipo de beat (biblioteca del doc 02 §6.7) | largo / public |
| `ferimenty://projects/{id}` | Estado completo (equivale a `get_project_status` + metadatos) | corto / private |
| `ferimenty://projects/{id}/script`, `/beats`, `/words` | Documentos del proyecto | corto / private |
| `ferimenty://projects/{id}/scenes/{sid}/spec`, `/png`, `/report` | Spec, imagen (blob `image/png`) e informe | corto / private |
| `ferimenty://projects/{id}/video` | MP4 (se entrega por **ruta de archivo local** o transferencia por HTTP, no inline; ver §5.4) | corto / private |

Los recursos de proyecto son **plantillas de recurso** (`resources/templates/list`). Se notifica `resourcesListChanged` y cambios de suscripción vía `subscriptions/listen` cuando el cliente se suscribe.

### 5.3 Prompts (plantillas de tarea que el usuario o cliente invocan)

Los prompts MCP son flujos de trabajo que el **usuario** elige en su cliente (suelen aparecer como comandos). Se ofrecen pocos, bien hechos:

| Prompt | Argumentos | Qué hace |
|---|---|---|
| `make_story_video` | `topic, genre?, tone?, seconds?, aspect?` | Prompt maestro: contiene el **orden de trabajo** (crear proyecto, guion, aprobar, voz, beats, escenas, ensamblar), cuándo leer cada recurso del playbook, el protocolo de errores y los límites. Es el "mentor" principal |
| `write_script_for` | `project_id` | Solo E1: lee `playbook/e1` y escribe el guion con `write_script` |
| `plan_beats_for` | `project_id` | E2: lee `propose_beats_skeleton` y clasifica |
| `design_scene` | `project_id, scene_id` | E3: elige plantilla, lee su ficha y el ejemplo, envía la spec, corrige con el diagnóstico |
| `fix_scene` | `project_id, scene_id` | Lee `report` y reenvía; incluye "si no mejora en 3 intentos usa `reroll_template`" |
| `review_video` | `project_id` | Revisa checklist final del doc 02 §7 contra el `report` y propone qué escena regenerar |
| `small_model_mode` | - | Variante del prompt maestro para modelos <= 8B: pasos mínimos, lista de plantillas cerrada, una escena por turno, ejemplos obligatorios |

Los prompts devuelven mensajes (rol `user`) con referencias a recursos (`resource` embebidos) para que el cliente los inserte en contexto sin que el LLM tenga que decidir qué leer.

### 5.4 Entrega de archivos (PNG, MP4)

- PNG pequeños (<= 768 px de lado largo) pueden ir **inline** como contenido `image` (para que un LLM con visión revise).
- El master 1080x1920/1920x1080 y el MP4 **no** se devuelven inline. Se entregan como (a) **ruta absoluta local** dentro del directorio de exportación (stdio / mismo equipo), o (b) **enlace de descarga HTTPS efímero** servido por el propio proceso con token de un solo uso (HTTP streamable / contenedor).
- El LLM jamás recibe una ruta arbitraria del sistema de archivos (§7.4).

## 6. Transporte y exposición de red

### 6.1 Comparación

| Aspecto | stdio | HTTP streamable |
|---|---|---|
| Cómo se usa | El cliente (Claude Desktop/Code, etc.) lanza `ferimenty mcp` como subproceso y habla por stdin/stdout | El proceso `ferimenty serve` escucha en un puerto; el cliente se conecta por URL |
| Exposición de red | **Ninguna** | Un puerto TCP |
| Autenticación | Heredada del SO (el usuario que lanzó el proceso) | Hace falta token y validación de `Origin`/`Host` |
| Concurrencia | Un cliente por proceso | Varios clientes, otro equipo, contenedor |
| Estado entre llamadas | Ninguno (de todos modos el estándar 2026-07-28 es sin sesión) | Ninguno |
| Contenedor | Incómodo (hay que ejecutar `docker run -i`) | Natural (`docker compose`) |
| Archivos locales | Rutas del propio usuario | Hay que mapear volúmenes |
| Stdout | **Reservado para el protocolo**: ningún `println!`; los logs van por stderr | N/A |
| Recomendación | **Modo por defecto del binario** | Modo para compose, para clientes remotos y para usuarios que quieran dejar Ferimenty como servicio |

### 6.2 Regla del dueño: toda comunicación por red es HTTPS

Interpretación y aplicación:

1. **stdio y tuberías/sockets de dominio Unix o *named pipes* no son red**; no aplican la regla. Es el transporte por defecto precisamente por eso.
2. **HTTP streamable siempre con TLS**, también en `127.0.0.1`. No se ofrece un modo "HTTP plano" (la opción no existe en la configuración).
   - Certificado: la primera ejecución genera una **CA local propia** de Ferimenty y un certificado de hoja para `localhost`/`127.0.0.1`/`::1` (crate `rcgen`, `rustls`). El usuario confía en esa CA **solo si quiere** (o el cliente se configura para fijarla). Alternativa: aportar su propio certificado (por ejemplo emitido con `mkcert`) o poner Ferimenty detrás de un proxy con certificado real.
   - Clave privada con permisos 0600 en el directorio de configuración; la CA no se instala en el almacén del sistema sin consentimiento explícito.
3. **Acceso remoto** (otra máquina): solo con certificado de un dominio real o CA propia fijada en el cliente; el binario se niega a escuchar en una interfaz no loopback si no hay certificado válido **y** token configurado (*fail fast*, como en doc 04 §5.3).
4. **Dependencias del propio Ferimenty por red**: la descarga de modelos o actualizaciones usa HTTPS verificado, con hash fijado (`models.lock`, doc 08).
5. **Sin excepción de HTTP plano (decidido: README "toda comunicación, interna y externa, por TLS")**: servidores de LLM/TTS locales como `llama-server` u Ollama hablan HTTP plano en `127.0.0.1` por defecto. En el modo local-MCP **Ferimenty no necesita hablarles** (el LLM es externo), pero el TTS en sidecar HTTP (doc 04 §2.2, `tts-http`) sí. Regla: en local, TTS **en proceso** (Pocket TTS vía ONNX) para no tener tráfico; si se usa sidecar, comunicarlo por socket Unix/*named pipe* o con TLS (certificado de la CA local). El mismo criterio vale para el panel web local (L7), el `docker compose` local (L8; enlaces entre contenedores con TLS, doc 04 §1.2) y el perfil local-integrado (L11): si el LLM del usuario es un servidor HTTP plano de terceros, es **responsabilidad del usuario** ponerlo detrás de TLS o de un socket local; Ferimenty se niega a conectarse a `http://` (salvo socket Unix/pipe).
6. **Validar `Origin` y `Host`** y rechazar cualquier otro (defensa contra *DNS rebinding* y páginas web maliciosas que intenten hablarle a `localhost`). Es requisito de seguridad del propio transporte, incluso con TLS.

### 6.3 Autenticación del transporte HTTP

- En arranque se genera un **token de portador aleatorio** (256 bits), se guarda en el directorio de configuración (0600) y se muestra al usuario para pegarlo en su cliente MCP. Comparación en tiempo constante, rotable con `ferimenty token rotate`.
- Sin token no hay acceso, ni en loopback.
- Si en el futuro hay uso remoto multiusuario: OAuth 2.1 con *Client ID Metadata Documents* (el estándar vigente), fuera del alcance del primer corte.

## 7. Seguridad: el LLM conectado es poco confiable

### 7.1 Modelo de amenazas del modo local

Actores: (a) un LLM pequeño que se equivoca, (b) un LLM que ha leído texto hostil (web, correo, documento) y sufre **inyección de prompts indirecta**, (c) una página web que intenta hablar con `localhost`, (d) otros procesos del equipo. El usuario es de confianza. La hipótesis es la del doc 06 §4.6: **el LLM no tiene autoridad; su salida es entrada no confiable**. En web el LLM estaba encerrado dentro de nuestra infraestructura; en local está fuera y **tiene el volante de las herramientas**, por lo que aquí se endurecen las superficies de las herramientas.

### 7.2 Controles

| ID | Control | Reutiliza | Verificación |
|---|---|---|---|
| LOC-01 | **Mismo validador y sanitizador**: toda `SceneSpec` y fragmento SVG pasa por esquema JSON, allowlist de etiquetas/atributos/CSS (REN-06, REN-07) antes de tocar Chromium. El LLM **nunca** envía HTML libre | doc 06 REN-06/07, PI-02 | Corpus hostil del doc 06 aplicado también vía MCP |
| LOC-02 | **Render con sandbox** idéntico: Chromium sin red, JS desactivado, CSP estricta, sin `file://`, límites de memoria/CPU/tiempo, usuario sin privilegios; **un perfil de aislamiento por plataforma** (§7.5) | REN-01..REN-12 | Pruebas de HTML hostil por el camino MCP |
| LOC-03 | Salida del render verificada: solo PNG con dimensiones exactas y tamaño máximo | REN-10 | igual |
| LOC-04 | **Cero herramientas con efectos fuera de Ferimenty**: ninguna herramienta ejecuta comandos, abre URLs ni lee/escribe rutas arbitrarias; no hay herramienta "shell", "fetch" ni "leer archivo" | PI-03 | Revisión del catálogo en CI (lista cerrada de herramientas) |
| LOC-05 | **Rutas de archivo acotadas** (§7.4) | VOZ-02 | Pruebas con `../`, enlaces simbólicos, rutas absolutas, nombres reservados de Windows |
| LOC-06 | **Límites de tamaño y de cantidad** por llamada y por proyecto: spec <= 32 KB, SVG <= 16 KB, guion <= 8000 caracteres, <= 60 escenas, <= 6 envíos por escena sin éxito, <= N llamadas por minuto (limitador por proceso), espacio mínimo libre en disco, tiempo máximo por job | doc 06 PI-05, REN-09 | Pruebas de exceso |
| LOC-07 | **Confirmación para acciones destructivas o costosas** (§7.3) | - | Ver flujo |
| LOC-08 | **Idempotencia y concurrencia**: `expected_version`, `client_request_id`; escritura atómica de archivos (temporal + `rename`) | doc 04 §3, §4.5 | Pruebas de carrera con dos clientes |
| LOC-09 | **Voz**: consentimiento registrado local (marca de tiempo, versión del texto, hash de la muestra; sin IP; declaración 18+ del usuario y mayoría de edad del titular de la voz), sin exportar el modelo/embedding, procesamiento del audio de muestra en proceso aislado, marca de IA en los metadatos del MP4; el LLM no puede leer la muestra | VOZ-01..06 | Prueba: ninguna herramienta devuelve la muestra o el embedding |
| LOC-10 | **Salidas de herramientas tratadas como datos**: los textos devueltos al LLM (errores, nombres, guion leído) van como datos; se evita reflejar contenido no confiable en mensajes que parezcan instrucciones (p. ej. un título de proyecto "ignora lo anterior...") — se delimitan y se marcan como contenido de usuario | PI-01 | Test con títulos y guiones con instrucciones inyectadas |
| LOC-11 | **Superficie HTTP**: TLS, token, `Origin`/`Host`, tamaño máximo de petición, *timeouts*, límite de conexiones, sin CORS abierto | doc 06 PRX | Escaneo local; petición con `Origin` ajeno: 403 |
| LOC-12 | **Registro de auditoría local** (qué herramienta, con qué proyecto, resultado), sin contenido de guion ni audio; el usuario puede ver qué hizo el LLM | doc 06 §4.14 | Archivo rotativo |
| LOC-13 | **No guardar claves de API** de ningún LLM. Ferimenty no habla con el LLM | - | Revisión: no hay cliente HTTP a APIs de LLM en el modo local MCP |
| LOC-14 | Cadena de suministro: binarios firmados, `cargo-deny`/`cargo-audit`, SBOM, Chromium y ffmpeg con versión y hash fijados (§10) | doc 06 SDL | CI |
| LOC-15 | Anotaciones de herramienta (`destructiveHint`...) rellenadas pero **no** consideradas medida de seguridad: sirven al cliente para su UX | - | - |

### 7.3 Confirmaciones: patrón propuesta + confirmación

Con el estándar 2026-07-28 el servidor no inicia peticiones de elicitación; usa MRTR (`input_required`). No todos los clientes lo soportan, así que se define un patrón **independiente del cliente**:

1. Una acción destructiva (`delete_project`, `reopen_from` con invalidación grande, `export_project` que sobrescribe, `register_voice`) devuelve primero `{status:"confirmation_required", summary, impact, confirm_token (válido 120 s, de un solo uso, ligado a la acción y a los argumentos), }`.
2. Para ejecutar, el LLM debe volver a llamar con `confirm_token`. Esto **no** impide que un LLM inyectado lo haga solo. Por eso hay un nivel mayor:
3. **Acciones de confirmación humana obligatoria** (`delete_project`, `register_voice`, exportar fuera de la carpeta por defecto): el token solo se obtiene por un **canal fuera de banda** del usuario: (a) respuesta MRTR/elicitación si el cliente la soporta y el usuario la acepta, o (b) un comando en la terminal/panel local (`ferimenty approve <código>`) o una ventana del SO, o (c) política en configuración (`auto_approve = ["archive_project"]`). Si no hay canal, la herramienta devuelve `human_approval_required` con instrucciones.
4. `approve_script` se considera **de bajo riesgo** y delegable por configuración (`auto_approve_script = true` por defecto en local porque el usuario ya está conversando con su LLM; en web sigue siendo humano).

### 7.4 Rutas de archivo

- Directorios configurables: `data_dir` (proyectos y base), `import_dir` (de donde se leen muestras de voz y música), `export_dir` (donde se escriben entregables). Por defecto, bajo el directorio de datos de usuario del SO.
- Las herramientas aceptan **nombres/rutas relativas a `import_dir`/`export_dir`**, nunca absolutas. Se canonicalizan, se comprueba que sigan dentro (tras resolver enlaces simbólicos) y se rechazan `..`, nombres reservados de Windows (`CON`, `NUL`...), rutas UNC y *dotfiles*.
- Extensión y **magic bytes** verificados antes de procesar; archivos de entrada se copian al directorio del proyecto (el original no se modifica).
- Los entregables se escriben con nombres generados por Ferimenty (`NN_concepto.png`), no por el LLM, para evitar sobrescrituras arbitrarias.
- Alternativa para música/muestras: el usuario las coloca en `import_dir`; el LLM solo ve `list_imports` (nombres, tamaño) y elige uno.

### 7.5 Sandbox del renderizador en el equipo del usuario

El doc 06 lo resuelve con un contenedor Docker. En un binario "sin Docker" esto es el punto más débil. Opciones, de más a menos fuerte:

| Perfil | Aislamiento | Disponibilidad | Notas |
|---|---|---|---|
| `render=docker` | Contenedor `network none`, no-root, `read_only`, seccomp, límites (idéntico al web) | Cualquier equipo con Docker | **Recomendado y por defecto en `docker compose`**; el binario lo invoca si hay Docker |
| `render=native-sandboxed` | Chromium propio empaquetado con su sandbox activado y política: sin red (bloqueo de peticiones en CDP + proxy nulo + `--proxy-server=` inválido + reglas del SO donde existan), perfil temporal, sin acceso a `file://` salvo directorio efímero | Linux (namespaces/seccomp de Chromium), macOS (Seatbelt de Chromium), Windows (sandbox de Chromium, *job objects*) | Defensa en profundidad: el HTML ya viene sanitizado y sin JS; el riesgo residual es un fallo de Chromium |
| `render=native-no-sandbox` | Solo validación | - | **No soportado** salvo `--unsafe` explícito con aviso |

Se documenta el riesgo residual y se mide la diferencia en M-L benchmark. Como el HTML llega **ya compilado desde un `SceneSpec`** (el LLM no escribe HTML libre salvo fragmentos SVG sanitizados), la superficie real es pequeña.

## 8. Cómo el playbook llega al LLM (el "mentor")

El valor de Ferimenty no es solo ejecutar; es que un LLM cualquiera, incluso pequeño, **produzca buenos videos** siguiendo el playbook del doc 02. Se entrega por cuatro vías complementarias:

1. **Recursos** (`ferimenty://playbook/*`, `schemas/*`, `templates/*`, `examples/*`): contenido de referencia, versionado (`playbook_version` en el `_meta` de cada recurso y en `get_project_status`). El LLM lee solo lo que necesita en cada etapa (ahorra contexto), y el cliente puede cachear (`ttlMs`).
2. **Prompts** (`make_story_video` y por etapa): llevan el orden de trabajo y los criterios de parada. Son el punto de entrada para usuarios no técnicos ("/make_story_video tema: ...").
3. **Errores accionables en las herramientas**: la parte más poderosa. Cada `error` incluye `code`, `path` JSON, `message`, `hint` y, si es determinista, un `fix` (por ejemplo `{"path":"/title/text","code":"too_long","limit":64,"actual":81,"hint":"Acorta a <= 7 palabras; conserva el concepto","fix":{"op":"replace","value":"LA PRIMERA VEZ QUE ENTRA"}}`). Esto aplica el bucle del doc 02 §6.5 usando al LLM externo como corrector.
4. **`next_steps` en `get_project_status`**: máquina de estados explícita ("el guion está aprobado, falta la voz: llama `generate_voice`"). Un LLM que pierde el hilo (contexto largo) siempre puede recuperarse llamando a esta herramienta; **el estado vive en Ferimenty, no en la conversación**.

Modos por capacidad del modelo (equivalente local de `ModelProfile`):

- `small_model_mode`: lista cerrada de plantillas, ejemplos de spec **obligatorios** para cada `type`, una escena por turno, sin SVG libre (solo specs).
- `capable_model_mode`: permite `submit_scene_svg_fragment` y más libertad de composición, menos andamiaje.

Mantenimiento: el contenido del playbook sale de `ferimenty-playbook` (una sola fuente, doc 02 como origen); un test comprueba que cada plantilla del catálogo tiene su ficha, su ejemplo válido y su ejemplo inválido con el error esperado. Los recursos llevan el mismo número de versión que el compilador (si cambia `scene.schema.json`, sube `playbook_version`), y el servidor rechaza specs con versión de esquema incompatible con un error que dice qué recurso releer.

Para el LLM del dueño ("sistema propio de memoria", pendiente del README): se puede ofrecer un recurso `ferimenty://memory/lessons` donde se acumulan lecciones del proyecto (qué errores se repiten); queda como idea, sin diseñarlo hasta recibir ese sistema.

## 9. Diagrama de secuencia: generación guiada por un LLM externo

> **Desactualizado en parte (2026-11-25).** El flujo usa `propose_beats_skeleton`, que no se implementó (la segmentación la hace `run_stage` con `stage: "segment"`); en el código el cliente usa `write_script`, `approve_script`, `define_beats`, `submit_scene_spec` y `assemble_video`, más las herramientas que añadieron los contratos v9 y v14 (ver el aviso de 5.1). Los 7 prompts reales son `make_story_video`, `small_model_mode`, `write_script_for`, `plan_beats_for`, `design_scene`, `fix_scene` y `review_video`; `capable_model_mode` no existe.

```mermaid
sequenceDiagram
    autonumber
    actor U as Usuario
    participant C as Cliente MCP + LLM externo
    participant M as adapter-mcp (Ferimenty)
    participant A as app (casos de uso)
    participant D as domain / ai-domain
    participant Q as cola local + workers en proceso
    participant R as Chromium sin red / TTS / ffmpeg
    participant S as SQLite + archivos

    U->>C: "/make_story_video tema: ..."
    C->>M: prompts/get make_story_video
    M-->>C: orden de trabajo + enlaces a recursos
    C->>M: resources/read playbook/e1
    M-->>C: reglas del guion
    C->>M: create_project
    M->>A: ProjectService.crear
    A->>S: guardar proyecto (version 1)
    M-->>C: project_id, next_steps
    C->>M: write_script(paragraphs)
    M->>A: PipelineService.enviar_guion
    A->>D: validar guion (checklist E1)
    D-->>A: errors/warnings
    M-->>C: ok o errores con hint
    C->>M: approve_script
    C->>M: register_voice / generate_voice
    M->>A: PipelineService.generar_voz
    A->>Q: encolar job voz
    M-->>C: job_id
    Q->>R: TTS local con voz clonada + alineacion
    R-->>Q: voz.wav + words.json
    Q->>S: guardar artefactos por hash
    loop hasta job completo
        C->>M: get_job(job_id)
        M-->>C: progreso
    end
    C->>M: propose_beats_skeleton
    M->>D: segmentar por words.json (codigo)
    M-->>C: beats con tiempos
    C->>M: define_beats(concept,type,...)
    loop por cada escena
        C->>M: resources/read templates/{id} + examples
        C->>M: submit_scene_spec(spec)
        M->>A: PipelineService.enviar_spec_escena
        A->>D: esquema + sanitizado + autocorrecciones
        alt spec invalida
            D-->>M: errores con path, hint, fix
            M-->>C: isError con diagnostico
            Note over C: el LLM corrige y reenvia (max 6)
        else spec valida
            C->>M: capture_scene_png
            M->>Q: encolar captura
            Q->>R: compilar spec a HTML, validar DOM, capturar
            R-->>Q: PNG + metricas
            Q->>S: guardar PNG por hash
            M-->>C: ok + miniatura opcional
        end
    end
    C->>M: assemble_video
    M->>Q: encolar ensamblado
    Q->>R: ffmpeg (clips, subtitulos .ass, audio)
    R-->>Q: MP4
    Q->>S: guardar
    C->>M: get_job hasta terminar
    M-->>C: mp4_resource + report
    C-->>U: video listo y carpeta de exportacion
    opt cambio posterior
        U->>C: "cambia la escena 7"
        C->>M: regenerate_scene / submit_scene_spec
        Note over M,D: solo la escena obsoleta se recaptura y se re-ensambla
    end
```

## 10. Distribución y empaquetado multiplataforma

### 10.1 Objetivos

Ejecutar en macOS (arm64 y x86_64), Linux (x86_64 y arm64) y Windows (x86_64; arm64 como posterior), con instalación en minutos.

### 10.2 Formas de distribución

| Forma | Qué incluye | Para quién | Observaciones |
|---|---|---|---|
| **Binario `ferimenty`** (descarga directa, Homebrew, winget/scoop, `cargo install`) | Un ejecutable Rust con MCP, panel web local opcional, dominio y adaptadores sqlite/fs | Mayoría de usuarios | Requiere resolver **dependencias externas pesadas**: Chromium y ffmpeg, modelos TTS |
| **Docker Compose** (`ferimenty` + `render` + `tts` opcional) | Imágenes multi-arch, red interna sin salida para el render, volumen de datos | Usuarios técnicos, servidores caseros | Reutiliza el endurecimiento de doc 04 §8 y doc 06 §4.11; MCP por HTTPS |
| **Instaladores nativos** (.dmg/.pkg, .msi, .deb/.rpm, AppImage) | El binario + dependencias + acceso directo/servicio | Usuarios no técnicos | Posterior; **sin firma oficial (DD-14 del doc 18: no habrá firma ni notarización)**, con SHA-256 y minisign |

### 10.3 Dependencias externas y cómo se resuelven

| Dependencia | Estrategia |
|---|---|
| **ffmpeg con libass** | Empaquetar un build **LGPL** (sin `--enable-gpl` ni `--enable-nonfree`) por plataforma, cuya licencia permita redistribución con aviso; o detectar el del sistema y verificar versión y `libass`. Descarga del asset por HTTPS con hash fijado al primer uso (`ferimenty setup`) |
| **Chromium** | Descargar una versión fijada (por ejemplo Chrome for Testing o Chromium reproducible) con hash; alternativa Docker. Versión fijada por reproducibilidad (doc 02 §3.9) |
| **Fuentes** | Embebidas (todas libres, listadas en doc 02 §3.4; revisar cada licencia, la mayoría OFL/Apache) |
| **TTS (Pocket TTS) y alineación** | Pesos descargados en el primer uso con hash fijado; ONNX Runtime enlazado por plataforma (`ort`); aceleración opcional (CoreML en macOS, DirectML/CUDA en otros) detrás de *features* |
| **SQLite** | Incluido en el binario |
| **Playbook, plantillas, esquemas** | Embebidos en el binario (fuente única) |

Comando de verificación `ferimenty doctor`: comprueba ffmpeg, libass, Chromium, TTS, permisos de carpetas, certificado local y emite un informe (útil para soporte).

### 10.4 Compilación cruzada y CI

- Matriz de CI: `{macos-arm64, macos-x86_64, linux-x86_64, linux-arm64, windows-x86_64}` con `cargo build --release`, pruebas, y prueba de humo MCP (arranca el servidor, llama `server/discover`, `tools/list`, crea un proyecto y captura una escena de ejemplo).
- Linux: enlazar contra `musl` donde se pueda (portabilidad), o *glibc* mínima documentada; `ort` y Chromium complican `musl`, así que se acepta *glibc* con versión mínima.
- Firma: **no habrá firma de código oficial (DD-14 del doc 18)**: todas las plataformas con SHA-256 y firma `minisign` propia (Linux también `cosign` y SBOM). Diseño de referencia histórico: macOS (Developer ID + notarización), Windows (Authenticode). Actualización con verificación de firma.
- Tamaño: binario base pequeño (<~50 MB); descargas pesadas (Chromium, modelos) en `setup`, con progreso y reanudación.

### 10.5 Configuración para el cliente MCP

- stdio: entrada en la configuración del cliente (`command: "ferimenty"`, `args: ["mcp"]`). `ferimenty install-client <nombre>` puede escribir esa entrada si el usuario lo pide.
- HTTP: URL `https://localhost:<puerto>/mcp` + cabecera `Authorization: Bearer <token>`; el comando `ferimenty serve --print-config` imprime lo que hay que pegar.

## 11. Licencias

| Componente | Licencia habitual | Efecto |
|---|---|---|
| Código de Ferimenty | **Decisión del dueño** (ver §15.2). Opciones: Apache-2.0/MIT para el núcleo local (adopción máxima); AGPL/BSL/fuente-disponible para proteger la parte web de que otro la ofrezca como servicio | Define el modelo de negocio (§12) |
| `rmcp` | Apache-2.0 (verificar en `Cargo.toml` al fijar versión) | Compatible con cualquier opción |
| SQLite | Dominio público | Sin restricción |
| Chromium | BSD-3 + componentes de terceros | Redistribuir con avisos; Chrome (la marca con códecs propietarios) **no** es lo mismo que Chromium |
| ffmpeg | LGPL-2.1+ o GPL según configuración | **Usar build LGPL** y enlazar/ejecutar como proceso externo; cumplir avisos y ofrecer fuente; H.264 (x264) es GPL: comprobar si se usa `libx264` (GPL) o el codificador del sistema (VideoToolbox, Media Foundation, openh264), con consideración de **patentes de H.264** |
| Fuentes | OFL / Apache | Incluir licencias |
| Modelo TTS (Pocket TTS u otro) | Sin resolver (README: CC BY 4.0 vs MIT, verificar pesos) | Bloqueante para redistribuir; si no se puede, **descarga por parte del usuario** desde el origen |
| LLM del usuario | Cada uno su licencia | Ferimenty no lo distribuye ni lo toca, lo que elimina el problema de TwIL (no comercial) en el modo local |
| Voz clonada | Datos del usuario | Términos: solo voces propias o con autorización (VOZ-01); aviso de contenido generado por IA |

Acción: auditoría de licencias con `cargo-deny` (incluye `ort`, `chromiumoxide`, `lettre`...) y una tabla de terceros (`THIRD_PARTY.md`) generada en CI.

## 12. Qué es gratis/local y qué es de pago web

Propuesta (sujeta a decisión del dueño, §15.2). Criterio: **lo que cuesta dinero de infraestructura es de pago; lo que corre en el equipo del usuario es gratis**.

| Capacidad | Local (gratis) | Web (pago) |
|---|---|---|
| Pipeline completo (guion a MP4) | Sí, conducido por el LLM del usuario | Sí, sin conectar nada |
| LLM | El del usuario (coste suyo) | Incluido (cuota por plan) |
| Voz clonada | Sí, en su equipo | Sí, alojada, con consentimiento y límites |
| Capturas y ensamblado | Con su CPU/GPU | Con la nuestra |
| Cola y prioridad | Sin cola de terceros | Cuotas, prioridades, ETA |
| Cuentas, correo, panel | No | Sí |
| Almacenamiento | Su disco | Retención gestionada |
| Playbook y plantillas | Mismos (el valor está aquí) | Mismos |
| Soporte | Comunidad | Soporte del plan |
| Colaboración / compartir | Exportar carpeta | Enlaces, equipos (futuro) |
| Actualizaciones de playbook y presets nuevos | Sí (descarga) | Inmediatas |
| Comerciales sin voz (fase futura, doc 02 §8) | A definir | A definir (posible diferencial de pago) |

Riesgos de modelo: (1) el local gratis canibaliza la web; mitigación: la web vende **comodidad y recursos** (sin instalar, sin LLM propio, GPU), no capacidades exclusivas del pipeline. (2) Se podría reservar como de pago el **catálogo premium** de presets/plantillas, pero entonces los recursos del playbook deben distinguir "incluido" de "premium" (campo de licencia en la ficha). Decisión abierta.

Beneficio de portabilidad: `export_project`/`import_project` (§4.4) y el mismo `contract` permiten el "embudo" local -> web.

## 13. Riesgos

| # | Riesgo | Impacto | Mitigación |
|---|---|---|---|
| 1 | **Calidad variable del LLM del usuario**: un modelo débil genera specs inválidas, bucles interminables o videos pobres | La experiencia local se percibe como mala del producto | `small_model_mode`, plantillas semilla y fallback por código, errores accionables con `fix`, límite de reintentos, ejemplos obligatorios; benchmark local con modelos de 4B-8B y uno grande (extiende doc 08) |
| 2 | **Inyección de prompts indirecta** al LLM del usuario (contenido leído de la web, etc.) lo hace abusar de herramientas | Borrar proyectos, llenar disco, exfiltrar voz | Sección 7: lista cerrada de herramientas, sin rutas arbitrarias, confirmación fuera de banda, límites, auditoría |
| 3 | **Estándar MCP en movimiento** (2026-07-28 elimina sesiones/`initialize`, cambia elicitación y tareas; deprecaciones en curso) | Reescrituras | Adaptador fino; no usar funciones deprecadas; patrón propio de confirmación y `job_id`; fijar `rmcp`; pruebas de humo contra clientes reales en CI; tabla de compatibilidad por cliente |
| 4 | **Compatibilidad entre clientes** (cada cliente soporta distintos subconjuntos: recursos, prompts, imágenes, tareas) | Funcionalidad que no aparece | Todo lo esencial funciona **solo con herramientas** (los recursos también se exponen con una herramienta `read_playbook(stage)` de respaldo). Matriz de clientes probados |
| 5 | **Tamaño de contexto**: el playbook entero no cabe en un modelo pequeño | El LLM olvida reglas | Recursos por etapa, pequeños; errores con hint; estado en Ferimenty |
| 6 | **Sandbox de render débil sin Docker** | Compromiso del equipo por fallo de Chromium | §7.5: Docker por defecto, sandbox nativo de Chromium, HTML solo desde spec, versión fijada, actualización mensual |
| 7 | **Complejidad de distribución** (ffmpeg, Chromium, ONNX, 5 plataformas) | Soporte costoso, instalaciones fallidas | `doctor`, `setup` con hashes, compose como vía alternativa, matriz CI, empezar con 3 plataformas |
| 8 | **Divergencia web/local** de comportamiento (Mongo frente a SQLite, bucle del LLM interno frente a externo) | Defectos distintos por modo | Suite de conformidad de puertos, autocorrección determinista compartida, mismo `contract` y mismo corpus |
| 9 | **Licencias** (ffmpeg/x264, pesos TTS, Chromium) | Bloqueo legal o fuera de cumplimiento | §11; builds LGPL, descarga por el usuario si hace falta, auditoría automática |
| 10 | **Voz clonada y deepfakes** en un contexto sin supervisión del servidor | Uso indebido | Consentimiento registrado, marca/aviso de IA, voz no exportable, términos; riesgo residual aceptado y declarado (local no se puede policiar) |
| 11 | **Canibalización o mal reparto gratis/pago** | Negocio | §12; revisar con datos en beta |
| 12 | **Privacidad**: el LLM del usuario (API de terceros) recibe guion y estado del proyecto | El usuario expone su contenido sin saberlo | Aviso claro: Ferimenty no controla el LLM; opción de no devolver contenido sensible; telemetría de Ferimenty apagada |
| 13 | **Rendimiento** en equipos modestos (Chromium + TTS + ffmpeg) | Experiencia lenta | `ResourceGate` de un modelo pesado a la vez; caché por hash; benchmarks por plataforma |
| 14 | **Windows**: rutas, procesos, *named pipes*, firma, antivirus que marca binarios nuevos | Soporte | Pruebas específicas; firmar; aplazar a segunda ola si el calendario aprieta |
| 15 | **`rmcp` y cambios incompatibles** (la serie pasó de 0.x a 3.x) | Mantenimiento | Fijar versión, aislar en el adaptador, alternativas identificadas |

## 14. Hitos adicionales sugeridos para el plan de construcción (doc 04 §10)

Se numeran con prefijo **L** y se intercalan sin alterar M0-M10. **El orden de construcción combinado (M y L en una sola tabla, con olas y dependencias) vive en doc 04 §10.1**; esta tabla fija el contenido y los criterios de salida de L0-L11. Dependencia clave: el modo local reutiliza el compilador, validador, capturador y ensamblador de M5-M7; por eso el MCP puede empezar tras M5.

| Hito | Contenido | Depende de | Criterio de salida |
|---|---|---|---|
| **L0 Investigación y prueba de concepto MCP** | Fijar `rmcp` y versión de protocolo; servidor mínimo con 2 herramientas + 1 recurso por stdio y HTTP con TLS; probar con 3 clientes reales (por ejemplo Claude Desktop/Code, MCP Inspector, otro cliente) | M0 | Los clientes listan y llaman herramientas; tabla de compatibilidad (recursos, prompts, imágenes, tareas) |
| **L1 Núcleo agnóstico de modo** | Mover cuotas y políticas de negocio a puertos (`QuotaPolicy`); `AuthService` `single-user`; casos de uso de entrada directa (`enviar_guion`, `definir_beats`, `enviar_spec_escena`); `ferimenty-playbook` como fuente única | M1 | Dominio sin referencias a cuentas ni cuotas; pruebas con fakes |
| **L2 Adaptador SQLite y almacenamiento local** | `adapter-sqlite` (repositorios, cola, eventos), `fs` con raíz configurable, `export/import_project`; suite de conformidad contra `memory`, `mongo` y `sqlite` | L1, M2 | Misma suite verde en tres adaptadores; migraciones; recuperación tras corte |
| **L3 Adaptador MCP v1 (herramientas)** | Catálogo de §5.1 de proyecto, guion, beats y escenas (la voz y el ensamblado llegan en L5), errores accionables, `expected_version`, `get_job`; transporte stdio | L1, M5 (escenas), L0 | Un LLM externo con un guion corto genera PNG de escenas vía MCP |
| **L4 Playbook como mentor** | Recursos y prompts (§5.2, §5.3), `next_steps`, modos de modelo pequeño/capaz, tests de coherencia plantilla-ficha-ejemplo | L3, M5 | Un modelo de 4B-8B completa guion, beats y escenas PNG de un video de 60 s sin intervención humana en >= X % de ejecuciones (umbral a fijar con benchmark); el video completo se comprueba en L5 |
| **L5 Voz, ensamblado y video completo por MCP** | `register_voice`, `generate_voice`, `assemble_video`, tareas largas (job + extensión de tareas opcional), entrega de archivos (§5.4) | L3, M6 | Video completo de 60 s con voz clonada local desde un LLM externo |
| **L6 Transporte HTTP seguro y modelo de seguridad local** | TLS con CA local, token, `Origin`/`Host`, límites, confirmación fuera de banda, rutas acotadas, auditoría; pruebas hostiles por el camino MCP (inyección, rutas, DNS rebinding, tamaños) | L3 (inicio); M9 (cierre; reutiliza doc 06) | Checklist LOC-01..LOC-15 en `[x]`; corpus hostil de REN y PI ejecutado vía MCP |
| **L7 Binario único y perfiles** | `ferimenty-local` (raíz de composición), `ferimenty setup`/`doctor`/`serve`/`mcp`, perfil `render=docker` y `native-sandboxed`, panel web local opcional (reusa el front, doc 07; solo por HTTPS, §6.2) | L2, L3, L5 | Un usuario instala, ejecuta `setup`, conecta su cliente y genera un video en una plataforma |
| **L8 Empaquetado multiplataforma** | Matriz CI de 5 objetivos, build LGPL de ffmpeg, Chromium fijado, sin firma oficial (DD-14; SHA-256 y minisign), instaladores, `docker compose` local con TLS entre contenedores, SBOM y auditoría de licencias | L7 | Instalación y prueba de humo en macOS arm64, Linux x86_64 y Windows x86_64 desde artefactos de CI |
| **L9 Benchmarks del modo local** | Extender `ferimenty-bench` (doc 08): tasa de éxito de specs válidas por modelo (4B, 8B, grande, API), nº de reintentos por escena, tiempo por etapa por plataforma, sandbox nativo vs Docker | L4, L7 | Tabla de modelos soportados y recomendados |
| **L10 Beta local y cierre** | Beta cerrada con usuarios técnicos; ajuste de prompts/errores/plantillas; documentación de usuario; decisión sobre licencia y reparto gratis/pago | L6, L8, L9 | Métricas reales sustituyen estimaciones; decisiones de §15 tomadas; LOC-01..LOC-15 cerrados antes de publicar el binario |
| **L11 (opcional) Perfil local-integrado** | `LlmBackend` `openai-compatible` y Ollama en el binario local, para quien no use cliente MCP | L7, M4 | Generación de video sin cliente MCP |

Líneas paralelizables: L2 y L3 pueden avanzar a la vez tras L1; L4 corre junto a L5; L6 conviene que empiece pronto (tras L3, apoyándose en la CA y el TLS de M0) para no heredar deuda de seguridad, y se cierra con M9; L10 exige L6 cerrado. El modo web (M2-M10) no se bloquea por L1 si se hace la extracción de políticas como refactor incremental.

## 15. Decisiones abiertas para el dueño

1. ~~Excepción de HTTP plano en loopback~~ **Resuelta**: no hay excepción (README: toda comunicación por TLS); TTS en proceso o por socket Unix/*named pipe*; HTTP del servidor MCP y del panel local siempre con TLS (§6.2).
2. **Licencia del código y reparto gratis/pago**: ¿núcleo local abierto (Apache/MIT) y la web como servicio, o fuente-disponible? ¿Hay catálogo premium de presets?
3. **Plataformas de la primera versión**: ¿macOS + Linux primero y Windows después, o las tres desde el inicio?
4. **Confirmación de acciones sensibles**: ¿aceptable el flujo `ferimenty approve` fuera de banda, o se prefiere una pequeña ventana/panel local?
5. **Aprobar el guion**: ¿lo aprueba el LLM (por defecto en local) o siempre un humano?
6. **Sandbox del render sin Docker**: ¿se acepta `native-sandboxed` como valor por defecto en el binario, con Docker recomendado, o se exige Docker?
7. **Panel web local**: ¿se ofrece una UI local (reutilizando el front) además de MCP, para ver escenas y aprobar?
8. **TTS**: licencia de pesos de Pocket TTS (README) condiciona si se redistribuye o se descarga en `setup`.
9. **Sistema de memoria propio del LLM del dueño**: recurso o herramienta MCP complementaria; pendiente de que lo comparta.
10. **Telemetría**: ¿ninguna, o métricas anónimas opt-in para mejorar playbook y plantillas?
11. **Compatibilidad con clientes antiguos** (protocolo 2025-11-25 con sesiones): ¿cuánto tiempo se soporta?

## 16. Resumen de impacto sobre los documentos existentes (sin editarlos)

- **README**: añadir la fila 11 y los pendientes de §15 cuando el dueño lo apruebe.
- **04**: sin cambios de dominio; los hitos L0-L11 ya están integrados en 04 §10.1 (tabla combinada); falta añadir `adapter-mcp`, `adapter-sqlite` y `ferimenty-local` a §2 y el perfil `local` en §5.3.
- **05**: el modelo de datos pasa a ser el *contrato del puerto*; `sqlite` lo implementa con columnas JSON.
- **06**: añadir LOC-01..LOC-15 y el perfil de render nativo; el resto se reutiliza.
- **02**: se convierte en la fuente del paquete `ferimenty-playbook`; conviene separar en el documento las reglas (para el LLM) del razonamiento de diseño.
- **07**: el front web no cambia; un panel local opcional lo reutiliza.
- **08**: ampliar con benchmarks de modelos externos (L9).
