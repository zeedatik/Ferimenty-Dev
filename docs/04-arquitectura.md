# 04 - Arquitectura de Ferimenty (hexagonal, Rust, Docker)

Estado: propuesta de diseño (fase 2). No contiene código del producto: los fragmentos de Rust son firmas ilustrativas para fijar el contrato, no implementación.

> **Estado vigente del código (2026-11-25, contrato v14).** Este documento es el diseño del servicio web en un VPS (workspaces `backend/` y `ai/`, cola Mongo con leases, workers pull, mTLS). Lo implementado es el núcleo **local**, que reduce y cambia ese diseño; los diagramas y tablas de abajo siguen siendo el diseño, y el código se describe aquí:
>
> | Diseño (este documento) | Código vigente en `main` |
> |---|---|
> | Un workspace por servicio (`backend/`, `ai/`) | Un solo workspace en `crates/*` ([14 §1](14-plan-construccion-nucleo.md#1-árbol-del-workspace-a)); el servicio Cloud es un árbol aparte (`ferimenty-cloud*`, [CLOUD-RUST](contratos/CLOUD-RUST.md)) |
> | `ScriptWriter`, `ScriptCritic`, `BeatPlanner`, `CodeGenerator` como traits | Roles de `ferimenty-app` sobre el único trait `LlmBackend` (`ScriptWriter`, `Critic`, `Segmenter`, `MemoryExtractor`, `SceneDirector`, `SceneAuthor`, `SceneFixer`) |
> | `SubtitleAligner` con cascada CTC, Whisper y proporcional | Solo `adapter-align-proportional` |
> | `SpeechSynthesizer`: Pocket TTS y sidecar HTTPS | `adapter-tts-say` (macOS), `adapter-tts-http` con el sidecar eSpeak NG y el motor Qwen3-TTS con MLX (descarga con hash, Python aislado, voces propias; contrato v14) |
> | `SceneCapturer` | `SceneCapturer` y `MotionCapturer` (motor animado, contrato v11) en `adapter-capture-chromium`, con CSP por hash (ENT-2) |
> | `VideoAssembler` | `adapter-ffmpeg`: clips desde PNG o desde fotogramas, caché de clips compartida con las variantes, `normalize_voice_sample` |
> | Biblioteca de símbolos y composición (no existían en el diseño) | Puros: `ferimenty-playbook` (821 iconos Tabler, glosario y recuperación léxica) y `ferimenty-scene` (composición, planos, plantillas de información) |
> | `JobQueue`, `JobSource`, `Mailer`, `ObjectStore` S3, `UserRepository` | No existen en el núcleo local: `JobRepository` sobre SQLite y trabajos en proceso; correo, usuarios y cuotas viven en Cloud (`ferimenty-cloud-core`) |
> | `ResourceGate` `semaphore`/`nvml` | `SemaphoreGate` con turno compartido entre procesos por archivo (`heavy-turn.lock`) para `llm`, `chromium` y `tts` |
>
> Puertos reales: entrada `ProjectService`, `PipelineService`, `SceneEditService`, `CatalogService`, `EventQuery`; salida `LlmBackend`, `SpeechSynthesizer`, `SubtitleAligner`, `SceneCapturer`, `MotionCapturer`, `VideoAssembler`, `ProjectRepository`, `JobRepository`, `EventStore`, `ArtifactStore`, `ResourceGate`, `ProgressSink` y `TokenSink` (`crates/ferimenty-ports/src/`). Diagrama de puertos y adaptadores, pipeline y máquinas de estado: [README de docs](README.md#pipeline-arquitectura-y-máquinas-de-estado-tal-como-están-hoy-en-el-código). Los Mermaid de este documento se renderizaron sin errores el 2026-11-25.

Documentos relacionados: 01 (análisis del código original, de donde heredamos dominio y orquestación), 02 (playbook de escenas PNG: etapas E0-E7, spec JSON de escena), 03 (modelos, VPS, cuotas, modelo pull con leases), 05 (modelo de datos Mongo), 06 (seguridad), 07 (front y marca), 08 (benchmarks), 09 (menores y marco legal), 10 (almacenamiento, costos y correo), 11 (modo local y MCP: hitos L0-L11, integrados en §10).

## 0. Decisiones de partida

| Tema | Decisión |
|---|---|
| Lenguaje | Backend y módulo de IA en Rust (tokio, axum, serde). Cada uno con su propio workspace Cargo y arquitectura hexagonal |
| Núcleo | Dominio puro (sin IO, sin reloj ni azar implícitos), puertos como traits, adaptadores intercambiables por configuración |
| Front | HTML/CSS/JS estático, sin build obligatorio, servido por un contenedor mínimo detrás del proxy |
| Datos | MongoDB (un solo nodo como *replica set* para tener transacciones y *change streams*) |
| Exposición | El reverse proxy es el único servicio con puertos publicados |
| Despliegue | **Un solo VPS** en producción: todo en Docker, imágenes multi-arquitectura (`linux/amd64`, `linux/arm64`). La Mac del dueño solo para desarrollo y pruebas (perfil `dev-mac`) |
| Cifrado | **Todo enlace por TLS**, interno y externo. mTLS **obligatorio** entre servicios con una CA interna propia (1.2); TLS público con Let's Encrypt (ACME) en el proxy; MongoDB con TLS requerido; API de correo y cualquier almacenamiento externo solo por HTTPS |
| IA | Workers como **contenedores del mismo VPS** con modelo **pull** y **leases**: salen hacia el backend, nunca reciben conexiones entrantes. Se conserva el contrato (puerto + mTLS) para poder mover workers a otro host algún día |
| Progreso | SSE desde el backend; los eventos se persisten (reanudables con `Last-Event-ID`) |
| Contenido no confiable | El HTML/SVG lo escribe un LLM: se valida, se sanea y se renderiza en un contenedor sin red |

## 1. Diagrama de despliegue

Es el esqueleto de referencia (cliente web, proxy, servidor de aplicación, servicio de IA, Mongo, API de correo, almacenamiento) adaptado a Docker y al modelo pull. **Todo corre en un solo VPS** y **todo enlace usa TLS**: el tramo público con certificado de Let's Encrypt (ACME) y todo el tráfico interno con **mTLS obligatorio** con certificados de una CA interna propia (1.2).

```mermaid
flowchart LR
    CW["Cliente web<br/>navegador"] -->|"HTTPS TLS 1.3<br/>cert Lets Encrypt"| RP

    subgraph HOST["Un solo VPS - Docker (en desarrollo: Mac con perfil dev-mac)"]
        direction LR

        subgraph NET_EDGE["red edge - unica con puertos 80/443 publicados"]
            RP["proxy<br/>Caddy: TLS publico ACME, HSTS, rate limit,<br/>cabeceras de seguridad, mTLS hacia el interior"]
        end

        subgraph NET_PKI["red pki - interna"]
            CA["pki<br/>CA interna intermedia<br/>emite certs de corta vida"]
        end

        subgraph NET_APP["red app - interna, solo mTLS"]
            FE["front<br/>estaticos HTML/CSS/JS"]

            subgraph APPSRV["backend - Servidor de aplicacion Rust"]
                direction TB
                M1["Autenticacion: contrasena + codigo<br/>por correo, y cuentas"]
                M2["Gestion de proyectos<br/>y pipeline"]
                M3["Cola de trabajos<br/>leases, prioridad, cuotas"]
                M4["Notificaciones<br/>puerto Mailer"]
                M5["Validacion de reglas<br/>de negocio"]
                M6["Capa de acceso<br/>a datos"]
                M7["SSE y API interna<br/>para workers"]
            end

            subgraph AISVC["Servicio de IA - workers Rust (contenedores)"]
                direction TB
                W1["ai-worker-llm<br/>LLM guion, LLM codigo a escena,<br/>validador de esquema,<br/>sanitizador anti-alucinacion"]
                W2["ai-worker-media<br/>TTS con clonacion, alineacion,<br/>captura PNG Chromium,<br/>ensamblado ffmpeg"]
            end
        end

        subgraph NET_DATA["red data - interna"]
            MG[("MongoDB<br/>replica set de 1 nodo<br/>requireTLS + cert de cliente")]
        end

        subgraph NET_LLM["red llm - interna"]
            LLM["llm<br/>llama-server o Ollama<br/>modelo residente<br/>tras sidecar TLS"]
        end

        FS[("Volumen storage<br/>PNG, wav, mp4")]
        MOD[("Volumen models<br/>GGUF, ONNX, solo lectura")]
    end

    RP -->|"mTLS"| FE
    RP -->|"mTLS /api"| APPSRV
    RP -->|"mTLS /internal<br/>cert de worker + token"| M7
    M1 & M2 & M3 & M5 --> M6
    M6 -->|"TLS + cert cliente"| MG
    M4 -->|"HTTPS (verifica cert publico)"| MAILAPI["API de correo externa<br/>HTTPS"]
    APPSRV --> FS
    W1 -->|"mTLS REST/JSON pull<br/>claim, heartbeat, complete"| M7
    W2 -->|"mTLS REST/JSON pull"| M7
    W1 -->|"mTLS HTTP OpenAI-compatible"| LLM
    LLM --> MOD
    W2 --> MOD
    CA -. "emite y renueva certificados" .-> RP
    CA -. emite .-> APPSRV
    CA -. emite .-> AISVC
    CA -. emite .-> MG
    CA -. emite .-> LLM
```

Lectura del diagrama:

- El "Servicio de IA" del esqueleto se materializa como **uno o más procesos `ferimenty-ai-worker`** con distintas capacidades, todos **contenedores del mismo VPS**. El mismo binario sirve como `ai-worker-llm` (cerca del LLM) y `ai-worker-media` (TTS, alineación, Chromium, ffmpeg), según su perfil. Así una capacidad podría moverse algún día a otro host sin cambiar código.
- El enlace "REST/JSON" entre app e IA es **pull**: el worker llama al backend (`/internal/v1/...`) por mTLS. Ese contrato (pull con leases) se conserva aunque hoy todo esté en un host: es lo que permitiría escalar a otro host sin rediseñar. El servicio de IA expone además un puerto de gestión solo para su red (salud, capacidades, métricas, *drain*), también con mTLS, nunca hacia internet.
- El backend es el único que habla con Mongo, la API de correo y el almacenamiento. Los workers suben artefactos al backend por la API interna (o los dejan en el volumen compartido, ver 4.3).
- `ai-worker-media` y el Chromium viven en redes sin salida a internet. Los procesos que se comunican por volumen, `stdin/stdout` o socket Unix dentro del mismo contenedor no usan red y no necesitan TLS; **todo lo que cruza TCP entre contenedores sí**.
- La API de correo es un servicio externo HTTPS: el `back` valida su certificado público (raíces del sistema) y solo ese destino está permitido en la red `egress`.
- El `/internal` solo se publica, si algún día hace falta un host de workers, en un *hostname* separado, siempre con certificado de cliente de la CA interna. El resto de `/internal` no es alcanzable desde el dominio público de la web.

### 1.2 Cifrado de todos los enlaces y CA interna

**Regla única: no existe ningún enlace en claro.** Ni entre contenedores, ni hacia servicios externos, ni en desarrollo.

| Enlace | Cifrado | Autenticación |
|---|---|---|
| Cliente -> proxy | TLS 1.2+ (1.3 preferido) con certificado público de Let's Encrypt | Servidor |
| Proxy -> front, proxy -> backend | **mTLS** (CA interna) | Ambos extremos; el backend solo acepta la identidad `proxy` en `/api` |
| Worker -> backend (`/internal`) | **mTLS** + token de worker + firma de resultados (doc 06) | Identidad del certificado del worker |
| Worker -> `llm` | **mTLS** (sidecar TLS delante de `llama-server`) | Ambos extremos |
| Backend -> MongoDB | TLS requerido (`requireTLS`) y certificado de cliente | Ambos extremos (+ usuario Mongo de mínimo privilegio) |
| Backend -> API de correo | HTTPS con verificación del certificado público | Servidor + clave de API |
| Backend -> almacenamiento externo (si se usa S3) | HTTPS con verificación | Servidor + credenciales |
| Almacenamiento local (volumen) y procesos del mismo contenedor | No es red | Permisos de sistema de archivos |
| Healthchecks y herramientas de operación (`mongosh`, backup) | TLS con el mismo cert del servicio | Idem |

**CA interna propia** (controles TLS-02 a TLS-06 del doc 06):

1. **Generación.** Una CA **raíz** se crea una sola vez, **fuera del VPS** (máquina del dueño, clave cifrada, copia en almacén offline) con un script versionado `deploy/pki/pki-init` (basado en `step` de smallstep u `openssl`); vigencia ~10 años. La raíz firma una **CA intermedia** (vigencia ~1 año) cuya clave sí vive en el contenedor `pki` (`step-ca`) como Docker secret, en la red `pki` interna, sin puertos publicados. El VPS solo contiene el certificado raíz público (el *trust bundle*) y la clave de la intermedia, nunca la clave raíz.
2. **Emisión por servicio.** Cada servicio recibe un certificado propio al arrancar: un *agente de certificados* (`step ca certificate` en el entrypoint, más `step ca renew --daemon` como tarea de fondo) se autentica ante `pki` con un token de aprovisionamiento de un solo uso generado por el `compose` y obtiene un certificado con **SAN = nombre DNS del servicio en la red Docker** (`backend`, `mongo`, `llm`, ...) y una **identidad URI** (`urn:ferimenty:svc:backend`), con usos de clave de servidor **y** cliente. La clave privada se genera dentro del servicio y nunca sale; los ficheros viven en un `tmpfs` (`/run/tls`).
3. **Corta vida y rotación.** Certificados de **24-72 h**, renovados automáticamente al 66 % de su vida y recargados en caliente (`rustls` con recarga en el `back` y los workers; `rotateCertificates` en MongoDB; recarga de Caddy). La intermedia se rota cada año con solapamiento (el *trust bundle* contiene la vieja y la nueva durante el cambio). La raíz se rota con un procedimiento documentado antes de caducar. Revocación = certificados cortos + lista de identidades denegadas en el backend + rotación de emergencia ensayada.
4. **Autorización por identidad.** Estar firmado por la CA no basta: cada servidor mantiene una lista de identidades permitidas por ruta (`/api` solo `proxy`; `/internal` solo `worker-*`; Mongo solo `backend`; `llm` solo `worker-llm`).
5. **Verificación en CI.** Pruebas automáticas (doc 06 TLS-06): cada servicio rechaza conexiones sin certificado, con certificado de otra CA, caducado o con identidad no permitida; un linter del `compose` y de la configuración falla si aparece `http://` hacia un servicio interno, `skip_verify`, `tlsInsecure`, `tlsAllowInvalidCertificates` o `--insecure`; `testssl.sh`/`sslyze` sobre el proxy.
6. **Desarrollo.** El perfil `dev-mac` usa **la misma CA** con una raíz de desarrollo (`make pki-dev`) y los mismos caminos de código: no hay un modo "sin TLS" ni bandera para apagarlo.

**TLS público (Let's Encrypt / ACME).** El proxy (Caddy) obtiene y renueva solo los certificados públicos por ACME: reto HTTP-01 en el puerto 80 (que solo sirve el reto y la redirección a HTTPS) o TLS-ALPN-01 en el 443; DNS-01 si se necesitan comodines. La cuenta ACME y los certificados persisten en el volumen `caddy-data`; las pruebas usan la CA de *staging* de Let's Encrypt; se publica un registro DNS `CAA` que limita quién puede emitir; alerta si queda menos de 14 días para caducar. Let's Encrypt **solo** cubre el tramo cliente -> proxy: el tráfico interno jamás usa certificados públicos.

### 1.3 Correspondencia con el esqueleto de referencia

| Módulo del esqueleto | Dónde vive en Ferimenty |
|---|---|
| Autenticación/A2F y cuentas | `ferimenty-app` (casos de uso) + `ferimenty-adapter-auth` (argon2id, códigos de un solo uso por correo, TOTP solo como factor extra invisible del admin, sesiones) |
| Notificaciones por correo | puerto `Mailer` + `ferimenty-adapter-mail-http` (API HTTPS; proveedor pendiente, adaptadores intercambiables) |
| Gestión de proyectos/pipeline | `ferimenty-domain` (máquina de estados, invalidación) + `ferimenty-app` (coordinador del pipeline) |
| Capa de acceso a datos | puertos `*Repository` + `ferimenty-adapter-mongo` |
| Validación de reglas de negocio | `ferimenty-domain` (políticas, cuotas, transiciones) |
| LLM de guion / LLM código -> escena | puertos `ScriptWriter`, `ScriptCritic`, `BeatPlanner`, `CodeGenerator` en el módulo de IA |
| TTS con clonación | puerto `SpeechSynthesizer` |
| Alineación | puerto `SubtitleAligner` |
| Validador de esquema | `ferimenty-ai-domain` (puro) |
| Validador anti-alucinación / sanitizador de HTML | `ferimenty-ai-domain` (lista blanca, puro) + comprobación DOM/píxeles en el adaptador de captura |
| Captura PNG Chromium | puerto `SceneCapturer` |
| Ensamblado ffmpeg | puerto `VideoAssembler` |
| Almacenamiento de archivos | puerto `ObjectStore` |

## 2. Estructura de repositorio y workspaces Cargo

```
ferimenty/
  contract/                      # crate compartido: DTO del cable (jobs, eventos, esquema de escena)
    ferimenty-contract/
  tls/                           # crate compartido sin logica de dominio: carga/recarga de certificados rustls, identidad del par
    ferimenty-tls/
  backend/                       # workspace Cargo 1
  ai/                            # workspace Cargo 2
  front/                         # HTML/CSS/JS estaticos
  deploy/                        # compose, Caddyfile, perfiles, scripts, pki/ (CA interna: pki-init, plantillas de certificados)
  bench/                         # ferimenty-bench (doc 08), reutiliza crates ai-domain y ai-app
  docs/
```

`ferimenty-contract` contiene solo estructuras `serde`, versiones del protocolo y los JSON Schema (`scene.schema.json`, mensajes de jobs). No contiene lógica. Lo usan los **adaptadores** de ambos lados (API interna del backend y cliente pull del worker), nunca el dominio: así el dominio no depende del formato del cable.

### 2.1 Backend (`backend/`)

| Crate | Capa | Contenido | Puede depender de |
|---|---|---|---|
| `ferimenty-domain` | Dominio | Entidades (`Usuario`, `Proyecto`, `Guion`, `Nodo`, `Escena`, `Artefacto`, `Trabajo`), máquina de estados, grafo de invalidación, cuotas y políticas, errores de dominio, eventos de dominio, presets de tono/restricciones/estilo | solo `std`, `serde`, `thiserror`, `chrono`/`time` (tipos), `uuid`. Sin tokio ni IO |
| `ferimenty-ports` | Puertos | Traits **entrantes** (casos de uso: `ProjectService`, `PipelineService`, `AuthService`, `QueueAdmin`) y **salientes** (`ProjectRepository`, `UserRepository`, `JobQueue`, `EventStore`, `Mailer`, `ObjectStore`, `PasswordHasher`, `OtpService` (códigos de un solo uso del login y de verificación), `TotpService` (solo factor extra del admin), `Clock`, `IdGenerator`, `UsageStore`) y sus DTO | `ferimenty-domain`, `async-trait` o `impl Future`, `futures` (tipos) |
| `ferimenty-app` | Aplicación | Implementa los casos de uso (entrantes) usando los puertos salientes: registro, login en dos pasos (contraseña + código por correo), CRUD de proyectos, coordinador del pipeline, encolado, *reaper* de leases, cuotas, ETA, fan-out de eventos | `domain`, `ports`, `tokio` (solo tareas y tiempo), `tracing` |
| `ferimenty-adapter-http` | Adaptador de entrada | API pública `/api/v1` con axum (servidor TLS que exige el certificado de cliente del `proxy`), SSE, middlewares (sesión, CSRF, rate limit, problem+json) | `ports` (traits entrantes), `domain` (tipos), `ferimenty-tls`, `axum`, `tower` |
| `ferimenty-adapter-internal-api` | Adaptador de entrada | API `/internal/v1` para workers (claim, heartbeat, progress, complete, fail, subida de artefactos); **mTLS obligatorio** (la identidad del certificado se comprueba contra la lista de workers) + token de worker | `ports`, `domain`, `contract`, `ferimenty-tls`, `axum` |
| `ferimenty-adapter-mongo` | Adaptador de salida | `ProjectRepository`, `UserRepository`, `JobQueue`, `EventStore`, `UsageStore`; conexión con TLS y certificado de cliente; índices y migraciones | `ports`, `domain`, `ferimenty-tls`, `mongodb`, `bson` |
| `ferimenty-adapter-mail-http` | Adaptador de salida | `Mailer` contra la API HTTPS del proveedor de correo elegido (`reqwest` con `rustls`, certificados verificados); un submódulo por proveedor; plantillas de correo | `ports`, `domain`, `reqwest` |
| `ferimenty-adapter-storage` | Adaptador de salida | `ObjectStore` con *features* `fs` (por defecto) y `s3` (opcional, solo HTTPS) | `ports`, `domain` |
| `ferimenty-adapter-auth` | Adaptador de salida | `PasswordHasher` (argon2id), `OtpService` (códigos aleatorios, guardados con HMAC y caducidad corta), `TotpService` (RFC 6238, solo admin) | `ports`, `domain` |
| `ferimenty-testkit` | Soporte de pruebas | Fakes en memoria de todos los puertos salientes, `FakeClock`, constructores de datos, suite de conformidad de puertos | `ports`, `domain` |
| `ferimenty-config` | Configuración | Esquema tipado de configuración, perfiles, validación (incluye guardas de licencia y producción) | `serde`, `figment` |
| `ferimenty-backend` | Binario (raíz de composición) | Lee configuración, construye adaptadores, los inyecta en `app`, arranca axum y las tareas de fondo | todos los anteriores |

### 2.2 Módulo de IA (`ai/`)

| Crate | Capa | Contenido | Puede depender de |
|---|---|---|---|
| `ferimenty-ai-domain` | Dominio | `SceneSpec` y enums cerrados (plantillas, fases, cámara), validador de esquema, **sanitizador de lista blanca** de SVG/HTML, compilador `spec -> HTML` estático, tokens de estilo, agrupación de palabras y generador de `.ass`, planificador de comandos ffmpeg (genera `argv`, no ejecuta), cálculo de beats a partir de `words`, política de autocorrección (correcciones deterministas), métricas de legibilidad puras | `std`, `serde`, `thiserror`, `html5ever`/`lol_html` (parseo, sin IO), `schemars`/`jsonschema` |
| `ferimenty-ai-ports` | Puertos | Salientes: `LlmBackend`, `ScriptWriter`, `ScriptCritic`, `BeatPlanner`, `CodeGenerator`, `SpeechSynthesizer`, `SubtitleAligner`, `SceneCapturer`, `VideoAssembler`, `ArtifactStore`, `JobSource` (cliente pull), `ResourceGate`, `Clock`. Entrantes: `StageExecutor`, `WorkerControl` | `ai-domain` |
| `ferimenty-ai-app` | Aplicación | Manejadores de etapa (`script`, `plan`, `voice`, `beats`, `scenes`, `assemble`), bucle de autocorrección, bucle del worker (claim, heartbeat en tarea aparte, cancelación), registro de capacidades, decoradores (`CascadeAligner`, `FallbackCodeGenerator`, reintento con feedback) | `ai-domain`, `ai-ports`, `tokio` |
| `ferimenty-ai-adapter-llm-llamacpp` | Salida | `LlmBackend` contra `llama-server` por HTTPS/mTLS (API compatible con OpenAI, gramática/JSON Schema, caché de prefijo, *streaming* cancelable) | `ai-ports`, `reqwest`, `ferimenty-tls` |
| `ferimenty-ai-adapter-llm-ollama` | Salida | `LlmBackend` contra Ollama (`/api/chat`, `keep_alive`, NDJSON) | `ai-ports`, `reqwest` |
| `ferimenty-ai-adapter-tts-pocket` | Salida | `SpeechSynthesizer` con Pocket TTS en proceso (ONNX con `ort`, o Candle) | `ai-ports`, `ort` |
| `ferimenty-ai-adapter-tts-http` | Salida | `SpeechSynthesizer` contra un sidecar HTTPS con mTLS (cualquier otro TTS) | `ai-ports`, `reqwest`, `ferimenty-tls` |
| `ferimenty-ai-adapter-align-ctc` | Salida | `SubtitleAligner` por CTC/ONNX | `ai-ports`, `ort` |
| `ferimenty-ai-adapter-align-whisper` | Salida | `SubtitleAligner` con `whisper-rs` (*feature*) | `ai-ports`, `whisper-rs` |
| `ferimenty-ai-adapter-align-proportional` | Salida | `SubtitleAligner` de reparto proporcional (sin ML) | `ai-ports` |
| `ferimenty-ai-adapter-capture-chromium` | Salida | `SceneCapturer`: Chromium local o por CDP (si fuera por red, con mTLS); comprobaciones DOM y de píxeles | `ai-ports`, `chromiumoxide` |
| `ferimenty-ai-adapter-ffmpeg` | Salida | `VideoAssembler` ejecutando `ffmpeg`/`ffprobe` con el plan de `ai-domain` | `ai-ports`, `tokio::process` |
| `ferimenty-ai-adapter-jobsource-http` | Salida | `JobSource` y `ArtifactStore` hablando con `/internal/v1` del backend por mTLS | `ai-ports`, `contract`, `ferimenty-tls`, `reqwest` |
| `ferimenty-ai-adapter-store-fs` | Salida | `ArtifactStore` sobre volumen compartido (modo por defecto: mismo VPS) | `ai-ports` |
| `ferimenty-ai-adapter-mgmt-http` | Entrada | Puerto de gestión del worker (mTLS): `/healthz`, `/readyz`, `/v1/capabilities`, `/metrics`, `POST /v1/admin/drain`, y utilidades `POST /v1/scenes/validate`, `/v1/html/sanitize` | `ai-ports`, `axum` |
| `ferimenty-ai-testkit` | Soporte | Fakes (LLM guionizado, TTS de tonos, capturador fijo), corpus, conformidad | `ai-ports`, `ai-domain` |
| `ferimenty-ai-config` | Config | Perfiles de modelo (`ModelProfile`), perfiles de despliegue, validación de licencias | `serde` |
| `ferimenty-ai-worker` | Binario | Raíz de composición del worker, selecciona adaptadores por perfil | todos |

### 2.3 Reglas de dependencia

```mermaid
flowchart BT
    DOM["domain<br/>puro"]
    PORTS["ports<br/>traits entrantes y salientes"]
    APP["app<br/>casos de uso"]
    AIN["adapter-in-*<br/>http, internal-api, mgmt"]
    AOUT["adapter-out-*<br/>mongo, mail-http, storage, llm, tts..."]
    BIN["bin<br/>raiz de composicion"]
    CONT["contract<br/>DTO del cable"]

    PORTS --> DOM
    APP --> PORTS
    APP --> DOM
    AIN --> PORTS
    AOUT --> PORTS
    AIN -.-> CONT
    AOUT -.-> CONT
    BIN --> APP
    BIN --> AIN
    BIN --> AOUT
```

Reglas, todas comprobables automáticamente:

1. `domain` no depende de nada del workspace y no usa tokio, reqwest, mongodb, axum ni acceso a archivos/red/reloj/azar. El tiempo y los ids llegan como parámetros o por `Clock`/`IdGenerator`.
2. `ports` depende solo de `domain`. Es la única superficie que los demás conocen.
3. `app` depende de `domain` y `ports`, **nunca** de un adaptador.
4. Un adaptador depende de `ports` (y `domain`, y opcionalmente `contract`), **nunca** de `app` ni de otro adaptador. Si dos adaptadores comparten lógica, esa lógica sube a `domain` o a una librería interna sin IO.
5. Solo los `bin` conocen los adaptadores concretos. Ahí se leen la configuración y se eligen las implementaciones (sección 4.3).
6. Los tipos del cable (`contract`) no cruzan hacia `domain`: el adaptador traduce.
7. El backend **no** depende de ningún crate del módulo de IA (ni al revés); solo comparten `contract` y `ferimenty-tls` (sin lógica de dominio). Así el worker podría vivir algún día en otro host y ser reemplazado.
8. Verificación: un *job* de CI ejecuta `cargo metadata` + un test de arquitectura (o `cargo-deny` con reglas de `bans`) que falla si aparece una arista prohibida; y `cargo tree -p ferimenty-domain` no debe listar crates de IO.

### 2.4 Diagrama hexagonal

```mermaid
flowchart LR
    subgraph IN["Adaptadores de entrada"]
        direction TB
        HTTP["http: REST + SSE"]
        INT["internal-api: pull de workers"]
        MGMT["mgmt-http: salud y metricas"]
        CLI["CLI de pruebas y bench"]
    end

    subgraph CORE["Nucleo"]
        direction TB
        subgraph PIN["Puertos de entrada"]
            UC["ProjectService<br/>PipelineService<br/>AuthService<br/>StageExecutor"]
        end
        APPL["app: casos de uso<br/>coordinador, bucle del worker"]
        DOMN["domain: entidades, estados,<br/>invalidacion, politicas,<br/>compilador de escenas,<br/>sanitizador"]
        subgraph POUT["Puertos de salida"]
            PO["Repository, JobQueue, Mailer,<br/>ObjectStore, LlmBackend,<br/>CodeGenerator, SpeechSynthesizer,<br/>SubtitleAligner, SceneCapturer,<br/>VideoAssembler"]
        end
        UC --> APPL
        APPL --> DOMN
        APPL --> PO
    end

    subgraph OUT["Adaptadores de salida - intercambiables"]
        direction TB
        O1["Mongo, fake en memoria"]
        O2["API de correo HTTPS, fake"]
        O3["fs, S3"]
        O4["llama.cpp, Ollama, fake"]
        O5["Pocket TTS, sidecar HTTPS, fake"]
        O6["CTC, whisper-rs, proporcional"]
        O7["Chromium local o CDP remoto"]
        O8["ffmpeg"]
    end

    HTTP --> UC
    INT --> UC
    MGMT --> UC
    CLI --> UC
    PO --> O1 & O2 & O3 & O4 & O5 & O6 & O7 & O8
```

## 3. Máquina de estados del pipeline (mejorada)

### 3.1 Qué mejora respecto al código original (doc 01, 2.2 y 1.4)

| Limitación original | Mejora |
|---|---|
| Un solo estado lineal sin retroceso | Estados de **hito** con transiciones de retroceso y **grafo de invalidación** por hash de entradas |
| Un fallo o cancelación deja el estado "como estaba" sin registro | Cada ejecución es un `StageRun` con su propio ciclo de vida (en cola, ejecutando, reintentando, fallida, cancelada), persistido y visible |
| Sin reintentos (TODO) | Reintentos con *backoff* a nivel de job y reintentos con feedback a nivel de escena; escena de respaldo por plantilla |
| Cancelación solo cooperativa dentro de un proceso | Cancelación distribuida por *lease* (el heartbeat devuelve `cancel_requested`) con guardado parcial |
| Editar no invalida nada | Editar marca artefactos como **obsoletos**; regenerar solo lo obsoleto |
| Carrera de lectura-modificación-escritura sobre el documento | `version` optimista por proyecto, `$set` por campo/nodo, *fencing token* en jobs |
| Etapa de audio antes de imágenes, todo serial | **Dos pistas independientes en paralelo** (voz y escenas) coordinadas por la cola; solo el ensamblado final depende de ambas |

### 3.2 Hitos del proyecto

Un proyecto está siempre en un hito **estable** (el último completado). Lo que está ocurriendo se describe con los `StageRun` activos, no con el hito.

**Orden voz/escenas: irrelevante.** La voz narra lo que se ve y los momentos clave fragmentan todo el guion; ninguna de las dos cosas necesita a la otra. Tras aprobar el guion hay **dos pistas independientes que corren en paralelo**: la **pista de voz** (TTS + alineación) y la **pista de escenas** (plan semántico, momentos clave a partir del texto, spec, HTML, validación y PNG). Solo el **ensamblado final** (ffmpeg -> MP4) depende de ambas: es ahí donde los momentos clave reciben su duración real a partir de `words.json`.

```mermaid
stateDiagram-v2
    [*] --> BORRADOR
    BORRADOR --> GUION_GENERADO: script OK
    GUION_GENERADO --> GUION_GENERADO: regenerar o reescribir guion
    GUION_GENERADO --> GUION_APROBADO: aprobar version (humano)
    GUION_APROBADO --> PRODUCCION: encolar pistas

    state PRODUCCION {
        [*] --> VOZ_PENDIENTE
        VOZ_PENDIENTE --> VOZ_LISTA: TTS + alineacion OK
        VOZ_LISTA --> [*]
        --
        [*] --> ESCENAS_PENDIENTES
        ESCENAS_PENDIENTES --> ESCENAS_LISTAS: plan + momentos clave + todas las escenas validas o con respaldo
        ESCENAS_LISTAS --> [*]
    }

    PRODUCCION --> LISTO_PARA_ENSAMBLAR: ambas pistas listas
    LISTO_PARA_ENSAMBLAR --> ENSAMBLADO: ensamblado OK
    ENSAMBLADO --> ENSAMBLADO: re-ensamblar tras editar
    ENSAMBLADO --> PRODUCCION: escena editada u obsoleta (solo su pista)
    LISTO_PARA_ENSAMBLAR --> PRODUCCION: estilo cambia u obsoleta una pista
    PRODUCCION --> GUION_APROBADO: texto de narracion cambia (ambas pistas obsoletas)
    GUION_APROBADO --> GUION_GENERADO: reabrir guion
    ENSAMBLADO --> ARCHIVADO: retencion
    ARCHIVADO --> [*]

    note right of GUION_GENERADO
        Retroceso = invalidar, no borrar.
        Los artefactos obsoletos se conservan hasta
        que se regeneran o vence la retencion.
    end note
```

Reglas:

- Todo retroceso se expresa como `reabrir_desde(etapa)`: el dominio calcula qué artefactos quedan obsoletos (3.4) y mueve el hito al valor correcto. No se borra nada de inmediato (permite "deshacer" y comparar).
- En `PRODUCCION` cada pista tiene su propio estado (`pistas.voz`, `pistas.escenas`: `pendiente | en_curso | lista | obsoleta`). Pueden terminar en cualquier orden y el hito avanza a `LISTO_PARA_ENSAMBLAR` cuando **ambas** están `lista` y vigentes.
- `LISTO_PARA_ENSAMBLAR` exige: `voz.wav` + `words.json` vigentes (pista de voz) y escenas con PNG vigente más `beats.json` (pista de escenas). Los `beats.json` **no llevan tiempos de voz**: se cortan por oraciones del guion con una duración *estimada* (palabras / 2.7 por segundo) y referencian oraciones por id; el ensamblador resuelve los tiempos reales cruzando `para_ids` con `words.json`.
- `ENSAMBLADO -> ENSAMBLADO` es legal (re-ensamblar), corrigiendo el rodeo del original con `EDITADO`; la edición se refleja en `StageRun` y en la marca `editado: true`.
- Cambiar la duración/estilo/formato del proyecto es un `reabrir_desde(...)` explícito, con aviso al usuario del coste.

### 3.3 Ciclo de vida de una ejecución de etapa (`StageRun`)

```mermaid
stateDiagram-v2
    [*] --> EN_COLA: encolar
    EN_COLA --> EJECUTANDO: claim (lease)
    EJECUTANDO --> EJECUTANDO: heartbeat o progreso
    EJECUTANDO --> COMPLETADA: complete OK
    EJECUTANDO --> COMPLETADA_CON_AVISOS: complete con escenas de respaldo
    EJECUTANDO --> REINTENTO: fallo transitorio o lease vencido
    REINTENTO --> EN_COLA: run_after = ahora + backoff
    REINTENTO --> FALLIDA: intentos agotados (dead letter)
    EJECUTANDO --> FALLIDA: fallo permanente
    EN_COLA --> CANCELADA: cancelar
    EJECUTANDO --> CANCELANDO: cancelar
    CANCELANDO --> CANCELADA: worker confirma o lease vence
    FALLIDA --> EN_COLA: reintentar manual (nueva generacion)
    CANCELADA --> EN_COLA: reanudar (conserva parciales)
    COMPLETADA --> OBSOLETA: entradas cambian
    COMPLETADA_CON_AVISOS --> OBSOLETA: entradas cambian
    OBSOLETA --> EN_COLA: regenerar
```

Cada `StageRun` tiene: `generacion` (entero que crece con cada regeneración; los resultados de una generación vieja se descartan), `input_hash`, `intentos`, `error` clasificado, `parcial: bool`, `warnings[]`.

### 3.4 Invalidación por hash de entradas

Cada artefacto guarda el `input_hash` con el que se produjo (texto, estilo, perfil de modelo, versión de plantillas, voz). El dominio expone una función pura `obsoletos(proyecto, cambio) -> Vec<ArtefactoRef>`.

| Cambio | Se invalida |
|---|---|
| Idea, duración, tonos o restricciones | Guion y todo lo posterior |
| Nueva versión de guion aprobada | Voz, plan, beats, escenas, ensamblado |
| Texto de un párrafo | Voz de ese bloque, `words`, beats que lo cubren, escenas de esos beats (opcional, con aviso), ensamblado (cada pista se invalida y regenera por su cuenta) |
| Voz de referencia | Voz completa, `words`, ensamblado (**ni los beats ni las escenas**: no dependen de la voz) |
| Preset de estilo o formato | Todas las escenas y el ensamblado |
| Spec o plantilla de **una** escena | Esa captura PNG y el ensamblado (el clip de las demás se reutiliza por hash) |
| Subtítulos o música | Solo ensamblado |

El ensamblador cachea clips por escena con clave `hash(png + audio + ass)` (mejora pendiente del código original, doc 01 punto 1.6).

### 3.5 Reintentos

Dos niveles, distintos y acotados:

1. **Dentro de la escena (determinista, no cuenta como intento de job)**: bucle de autocorrección del doc 02 (6.5): validación -> correcciones deterministas -> parche JSON por el LLM, máximo 2-3 iteraciones; si se agota, plantilla semilla con los textos (`origen = respaldo`). La etapa termina `COMPLETADA_CON_AVISOS` y el usuario puede pedir "mejorar esta escena" después.
2. **Del job (infraestructura)**: fallos transitorios (timeout al LLM, Chromium caído, lease vencido, OOM de un worker) -> `REINTENTO` con *backoff* (4.4). Los fallos permanentes (entrada inválida, esquema imposible, cuota, licencia) no se reintentan.

Reglas adicionales: el JSON inválido del LLM se reintenta con el error como feedback (máx. 3, lo que el original dejó en TODO); un bloque que falla **no** repite los ya completados (reanudación por artefactos, 4.5).

### 3.6 Regeneración de escenas

- `POST .../scenes/{n}/regenerate` con `modo`:
  - `reroll`: nueva semilla/temperatura, misma spec de partida.
  - `corregir`: el usuario aporta una indicación; el LLM recibe spec actual + indicación y devuelve un parche.
  - `plantilla`: fuerza otra plantilla del catálogo (sin LLM, solo compilador).
  - `texto`: el usuario edita directamente slots (título, chip) y se recompila sin LLM.
- Se crea un job de un solo ítem con `generacion + 1`, prioridad **P1** si es manual (el usuario está esperando el resultado) y **P4** si es "regenerar todo" (tabla de 4.4).
- La escena anterior se conserva como versión (`escenas[n].versiones[]`, máx. 5) para volver atrás.
- Variedad forzada: el selector excluye la plantilla/cámara usadas en las dos escenas vecinas.
- Solo se re-captura esa escena; el ensamblado se vuelve a pedir a demanda (`ENSAMBLADO -> ESCENAS_LISTAS` hasta re-ensamblar).

### 3.7 Cancelación

```mermaid
sequenceDiagram
    participant U as Usuario
    participant B as Backend
    participant DB as Mongo
    participant W as Worker

    U->>B: POST /projects/{id}/cancel
    B->>DB: jobs en cola -> CANCELADA
    B->>DB: jobs con lease -> cancel_requested = true
    B-->>U: 202 Accepted + evento stage.canceling
    W->>B: POST heartbeat
    B-->>W: 200 cancel_requested = true
    W->>W: CancellationToken, corta el stream del LLM
    W->>B: POST complete con parcial y canceled = true
    B->>DB: guarda artefactos parciales, StageRun = CANCELADA
    B-->>U: SSE stage.canceled
    Note over B,W: Si el worker no confirma en 30 s, el lease vence y el reaper cierra el job
```

- Los artefactos parciales quedan guardados y marcados `parcial`; "reanudar" crea un job nuevo que los reutiliza.
- El hito del proyecto no avanza ni retrocede por cancelar.
- Cancelar es idempotente. Se puede cancelar por proyecto, por etapa o por escena.
- El ensamblado y la captura de una sola escena son cancelables: se mata el proceso hijo (ffmpeg/Chromium) y se borra su salida temporal.

## 4. Cola asíncrona de trabajos

### 4.1 Flujo del pipeline y colas por etapa

Una cola lógica por tipo de recurso. Cada una se consume con capacidades distintas (por eso los workers pueden ser contenedores distintos del mismo VPS: `llm` y `media`; y, si algún día hiciera falta, alguno podría vivir en otro host). La **pista de voz** y la **pista de escenas** parten ambas de `GUION_APROBADO` y son independientes entre sí.

```mermaid
flowchart TD
    A["Crear proyecto<br/>BORRADOR"] --> S1["cola script<br/>E1 guion + critico<br/>capacidad llm-4b"]
    S1 --> G["GUION_GENERADO"]
    G -->|aprobar version| GA["GUION_APROBADO"]
    GA --> V["pista VOZ - cola voice<br/>EV TTS por bloques de parrafos<br/>capacidad tts"]
    V --> AL["cola align<br/>words.json<br/>capacidad align"]
    AL --> VL["VOZ_LISTA"]
    GA --> P["pista ESCENAS - cola plan<br/>E2 clasificacion semantica<br/>capacidad llm-4b"]
    P --> BT["cola beats<br/>E2 corte por oraciones del guion<br/>duracion estimada, CPU ligera"]
    BT --> SC["cola scenes<br/>E3 spec, E4 compilar,<br/>E5 validar, E6 PNG<br/>bloques de 2-4 escenas<br/>capacidad code-llm + render"]
    SC -->|escena invalida| LOOP["autocorreccion x3<br/>luego plantilla de respaldo"]
    LOOP --> SC
    SC --> EL["ESCENAS_LISTAS"]
    EL --> JN{"ambas pistas listas"}
    VL --> JN
    JN --> LA["LISTO_PARA_ENSAMBLAR"]
    LA --> AS["cola assemble<br/>E7 resuelve tiempos reales con words.json<br/>ffmpeg: clips, ASS, audio<br/>capacidad render"]
    AS --> EN["ENSAMBLADO"]
    EN -.->|editar o regenerar| SC
```

Mapeo con el playbook (doc 02): E0 se resuelve en el backend al crear el proyecto (elección de preset y reparto); E1 -> `script`; EV -> `voice`+`align` (pista de voz); E2 -> `plan`+`beats` (los beats se cortan por oraciones del guion, **sin esperar a la voz**; el doc 02 se alinea con esto); E3-E6 -> `scenes` (el bucle de validación necesita Chromium, por lo que el worker de escenas declara `code-llm` + `render`; el `render` es local al contenedor `media` o un sidecar CDP en la misma red interna con mTLS); E7 -> `assemble`, la única etapa que espera a ambas pistas.

### 4.2 Colección `jobs` en Mongo

| Campo | Significado |
|---|---|
| `_id` | ObjectId |
| `queue` | `script`, `plan`, `voice`, `align`, `beats`, `scenes`, `assemble` |
| `proyecto_id`, `usuario_id` | Propietario |
| `items` | Lista acotada de ítems del bloque (`nodo_id`, `bloque: [desde, hasta]`) |
| `requires[]` | Capacidades exigidas (`llm-4b`, `code-llm`, `render`, `tts`...) |
| `allow_nc` | `false` por defecto; `true` solo si el proyecto es del dueño y puede usar modelos no comerciales |
| `prio` | 0-4 (P0 la más urgente; tabla única en 4.4, idéntica a doc 03 §7.1) |
| `vt` | Tiempo virtual para reparto justo entre usuarios (4.6) |
| `estado` | `waiting`, `queued`, `leased`, `succeeded`, `failed`, `canceled`, `dead` |
| `intentos`, `max_intentos` | Intentos por fallo; contador aparte `lease_expirations` |
| `run_after` | No reclamable antes de esta fecha (backoff) |
| `lease` | `{worker_id, epoch, expira_en, ultimo_heartbeat}`; `epoch` es el *fencing token* |
| `cancel_requested` | Se entrega en la respuesta del heartbeat |
| `generacion`, `input_hash` | Ver 3.4 |
| `idempotency_key` | Único mientras el job esté activo |
| `payload_ref` | Referencias a artefactos de entrada (no se guardan blobs en `jobs`) |
| `resultado` | Resumen: artefactos producidos, métricas (tokens, ms), `warnings` |
| `error` | `{codigo, clase, mensaje, retryable}` |
| `creado_en`, `actualizado_en`, `terminado_en` | Auditoría; TTL para terminados |

Índices: `{estado, queue, prio, vt, run_after}` para el claim; `{idempotency_key}` único parcial (`estado ∈ {waiting, queued, leased}`); `{lease.expira_en}` parcial en `leased`; `{proyecto_id, queue}`; TTL sobre `terminado_en` para `succeeded` y `canceled`.

### 4.3 Claim, lease, heartbeat

- **Claim**: `findOneAndUpdate` atómico sobre `{estado:"queued", run_after:{$lte:now}, queue:{$in:colas_del_worker}, requires:{$not:{$elemMatch:{$nin:capacidades}}}, allow_nc: …}` ordenado por `{prio:1, vt:1, _id:1}`; fija `estado:"leased"`, incrementa `lease.epoch` y `intentos`, y devuelve el job. El long-poll (hasta ~25 s) evita consultas vacías.
- **Lease**: TTL 60 s. El worker envía `heartbeat` cada 15 s desde una **tarea independiente** (no se bloquea con la generación del LLM). La respuesta lleva `cancel_requested` y la nueva expiración.
- **Fencing**: todas las llamadas del worker incluyen `lease.epoch`; si no coincide con el actual, el backend responde `409` y el worker aborta sin escribir (evita que un worker "zombi" pise el resultado de otro).
- **Reaper**: tarea del backend cada 15 s; los `leased` con `expira_en < now` vuelven a `queued` (incrementa `lease_expirations`, máx. 5 antes de `dead`).
- **Quién escribe qué**: el worker nunca toca Mongo. Solo habla con la API interna; el backend valida el esquema de cada resultado antes de aceptarlo (doc 03, 8.2).
- **Artefactos**: dos modos por perfil. `fs-compartido` (el modo actual: worker y backend montan el mismo volumen, el worker deja el archivo y notifica la ruta relativa + hash) y `subida` (workers remotos: `PUT /internal/v1/artifacts/{id}` en trozos con hash SHA-256; solo hará falta si algún día un worker corre en otro host). El backend verifica hash y tamaño y registra el artefacto.

### 4.4 Prioridad, aging, backoff, dead-letter

- **Prioridades**: una **tabla única**, idéntica a la de doc 03 §7.1. Cuanto menor el número, antes se atiende; dentro de un mismo nivel desempata la cola justa (`vt`).

| Nivel | Nombre | Qué trabajos entran | Qué significa, en palabras simples |
|---|---|---|---|
| **P0** | Inmediato | Guion rápido (modo instruct) | Lo más urgente: la persona acaba de pulsar "crear" y mira la pantalla; la primera respuesta debe llegar enseguida. |
| **P1** | Alguien está esperando | **Regeneración manual de una escena** (`reroll`, `corregir`, `plantilla`, `texto`) y etapas cortas (TTS por bloque, alineación, ffmpeg de un clip o del ensamblado) | Hay una persona esperando justo ese resultado, o es un trabajo corto que acaba algo ya empezado. Es poco trabajo y se despacha pronto. |
| **P2** | Normal | Escenas en modo rápido del video encargado | El trabajo corriente de producir un video; avanza por orden de llegada con reparto justo entre usuarios. |
| **P3** | Calidad (opcional) | Modo thinking / calidad | Más lento y solo a petición; no debe hacer esperar a quien usa el modo rápido. |
| **P4** | Segundo plano | "Regenerar todo", lotes, y los trabajos de quien superó su cuota blanda | Lo menos urgente: se hace con lo que sobre. Nadie lo está mirando segundo a segundo. |

  **Por qué regenerar una escena va antes que "regenerar todo":** regenerar una escena es un trabajo corto (uno o dos minutos de LLM) y hay una persona delante de la pantalla esperándolo; si hiciera cola detrás de un "regenerar todo" (decenas de escenas, muchos minutos) el editor parecería roto. Atender primero lo corto cuando alguien espera reduce la espera media sin retrasar de forma apreciable lo largo. Para que no sirva para colarse: máximo 3 regeneraciones manuales pendientes por usuario, cuentan en la cuota blanda y, al excederla, pasan a P4.
  Las etapas de un proyecto ya iniciado reciben un pequeño bonus (aproximación a SRPT) para no dejar videos a medias.
- **Aging**: una barrida cada minuto sube un nivel de urgencia `prio` (hacia P1 como mínimo; nunca a P0) a los jobs que llevan más de 10 min esperando. Evita inanición de P3/P4.
- **Backoff**: `run_after = ahora + min(300 s, 5 s * 2^(intentos-1)) * (1 ± 0.2)` (jitter). Fallos que no consumen intento: lease vencido por apagado limpio del worker (`drain`), `409` por *fencing*.
- **Dead-letter**: al superar `max_intentos` (3 por defecto) el job pasa a `dead`, se conserva 30 días con el error completo y los últimos logs, se emite `stage.failed` al usuario con opción de "reintentar" y se avisa al administrador (correo opcional). Reintento manual = job nuevo con `generacion + 1`. Un `input_hash` que muere dos veces se marca *poison* y exige intervención.
- **Cuarentena de worker**: N fallos consecutivos (por defecto 5) de un mismo worker lo ponen en cuarentena 10 min (no recibe claims) y alertan.

### 4.5 Bloques e idempotencia

- **Bloques**: las etapas con muchos ítems se parten en jobs pequeños: escenas en bloques de 2-4 (perfil CPU: 2), voz en bloques de ~5 párrafos, ensamblado en clips por escena + un job de concatenado. Ventajas: cancelación fina, un fallo no pierde lo ya hecho, mejor reparto justo, y el *prefix cache* del LLM se reutiliza dentro del bloque.
- **Idempotencia**:
  - `idempotency_key = hash(proyecto_id, etapa, items, generacion, input_hash)`; el backend rechaza duplicados con el job existente (el cliente puede reenviar `POST` con `Idempotency-Key` sin crear trabajo doble).
  - El resultado es **direccionable por contenido**: el artefacto se identifica por hash; un `complete` repetido con el mismo hash es un no-op con éxito.
  - **Reanudación**: al reclamar, el worker pregunta qué ítems del bloque ya tienen artefacto vigente (mismo `input_hash`) y los salta. Un reintento no repite trabajo ni gasta tokens.
  - Escrituras de resultado con `generacion` comprobada: si el proyecto ya está en otra generación, el resultado se guarda como obsoleto y no cambia el hito.

### 4.6 Reparto justo y cuotas blandas por usuario

- **Cola justa**: *weighted fair queuing* sencillo. Al encolar se asigna `vt = max(vt_global, vt_ultimo_del_usuario) + coste/peso`, donde `coste` se estima en tokens o segundos (`escenas * tokens_estimados`, segundos de audio) y `peso` depende del nivel de cuota. El claim ordena por `(prio, vt)`: quien más ha pedido recientemente queda detrás, sin bloquearlo.
- **Cuota blanda** (doc 03 sec. 7): ventana móvil de 24 h (~20 min de video generado, configurable). Al superarla, sus trabajos nuevos se encolan con `prio` degradada (un nivel o dos) y peso menor; no hay error. La contabilidad vive en `usage` (créditos de cómputo: tokens + segundos de audio).
- **Cuota dura anti-abuso** (~200 min/día o 60 videos/día): `429` con `Retry-After` y mensaje; revisión manual.
- **Concurrencia por usuario**: 1 proyecto activo + 2 en cola. **Admisión global**: si la ETA sobrepasa el umbral o la RAM libre es baja, el backend difiere el encolado (el proyecto queda `EN_COLA` con ETA honesta).
- **ETA**: `espera = tokens_en_cola_por_delante / tok_s_agregados + tiempo_propio` (doc 03 sec. 4), con `tok_s` medido por los workers y publicado en sus heartbeats (media móvil). Se muestra en SSE como `queue.position`.

### 4.7 Diagrama de secuencia: envío de proyecto -> cola -> worker -> resultado -> SSE

```mermaid
sequenceDiagram
    autonumber
    participant F as Front (navegador)
    participant P as Proxy
    participant B as Backend
    participant M as Mongo
    participant W as ai-worker-llm
    participant L as llm (llama-server, mTLS)

    F->>P: POST /api/v1/projects (idea, duracion, estilo) por HTTPS
    P->>B: mTLS (sesion + CSRF)
    B->>B: validar reglas de negocio y cuota
    B->>M: insertar proyecto BORRADOR
    B-->>F: 201 {id}
    F->>P: GET /projects/{id}/events (SSE)
    P->>B: conexion abierta por mTLS, Last-Event-ID
    B-->>F: event: snapshot

    F->>P: POST /projects/{id}/script/generate (Idempotency-Key)
    P->>B: mTLS
    B->>M: transaccion: StageRun EN_COLA + job queued + evento
    B-->>F: 202 {stage_run_id, eta}
    B-->>F: SSE stage.queued {posicion, eta}

    W->>B: POST /internal/v1/jobs/claim por mTLS (capacidades, long-poll)
    B->>M: findOneAndUpdate (prio, vt) -> leased, epoch+1
    B-->>W: 200 job {payload, lease}
    B-->>F: SSE stage.started

    loop mientras el LLM genera
        W->>L: chat completion stream con JSON Schema
        L-->>W: tokens
        W->>B: POST progress (paso, tokens/s)
        B->>M: evento persistido (seq)
        B-->>F: SSE progress
    end
    par heartbeat independiente cada 15 s
        W->>B: POST heartbeat (epoch)
        B-->>W: 200 {cancel_requested: false}
    end

    W->>W: validar esquema y sanear (ai-domain)
    W->>B: POST complete (artefactos, metricas, hash)
    B->>B: validar esquema del resultado y generacion
    B->>M: transaccion: artefactos + StageRun COMPLETADA + hito GUION_GENERADO + evento
    B-->>W: 200 (idempotente)
    B-->>F: SSE stage.completed + project.state_changed
    B->>B: Mailer.notificar (si el usuario lo pidio)
    F->>P: GET /projects/{id} (refrescar vista)
```

Entrega de eventos: el backend escribe cada evento en la colección `events` con un `seq` monótono por proyecto, dentro de la misma transacción que el cambio de estado (patrón *outbox*). Un único *change stream* (o sondeo cada 500 ms si no hay replica set) alimenta un `tokio::sync::broadcast` por proyecto; cada conexión SSE lee primero los eventos con `seq > Last-Event-ID` y luego se engancha al *broadcast*. Reiniciar el backend o recargar la página no pierde el progreso.

## 5. Puertos y adaptadores por herramienta

### 5.1 Módulo de IA

| Puerto (trait) | Responsabilidad | Adaptadores | Se elige por |
|---|---|---|---|
| `LlmBackend` | Chat con `system`/`user`, salida estructurada (JSON Schema/GBNF), *streaming*, cancelación, presupuesto de razonamiento, descarga de modelo | `llamacpp` (llama-server, API OpenAI), `ollama`, `fake` | `[llm.backend.<rol>].adapter` |
| `ScriptWriter` | Generar y reescribir guion | `LlmScriptWriter` (sobre `LlmBackend` + `ModelProfile` + prompts embebidos) | `[roles.script_writer].model_profile` |
| `ScriptCritic` | Evaluar con rúbrica, score determinista contra umbral | `LlmScriptCritic` | `[roles.critic].model_profile` |
| `BeatPlanner` | Clasificar oraciones en `concept`/`type`/`phase` | `LlmBeatPlanner` (JSON Schema), `RuleBeatPlanner` (heurística sin LLM, respaldo) | `[roles.planner]` |
| `CodeGenerator` | Producir `SceneSpec` y, si procede, fragmento SVG acotado; recibir parche de corrección | `LlmCodeGenerator` con **perfil de modelo** (Qwen3-8B, Seed-Coder, TwIL), `FallbackCodeGenerator` (decorador: primario -> secundario), `TemplateCodeGenerator` (sin LLM, plantilla semilla) | `[roles.code_generator].model_profile` |
| `SpeechSynthesizer` | `sintetizar(texto, voz: VozRef)`, embedding de voz cacheable, silencio para texto vacío | `pocket` (ONNX/Candle), `http` (sidecar con mTLS: Kokoro+OpenVoice, Chatterbox, otro), `fake` | `[tts].adapter` |
| `SubtitleAligner` | `alinear(wav, texto) -> palabras con tiempos` | `ctc` (ONNX), `whisper` (`whisper-rs`), `proportional`; decorador `CascadeAligner` con el orden de la lista | `[aligner].cascade = ["ctc","whisper","proportional"]` |
| `SceneCapturer` | Abrir HTML, comprobaciones DOM, captura PNG, métricas de píxeles | `chromium-local`, `chromium-cdp` (sidecar remoto), `fake` | `[capture].adapter` |
| `VideoAssembler` | Ejecutar el plan ffmpeg (clips, concat, ASS, mezcla), `ffprobe` | `ffmpeg`, `fake` | `[assembler].adapter` |
| `ArtifactStore` | Leer/escribir artefactos por hash | `fs` (volumen compartido), `backend-http` (subida al backend), `memory` | `[artifacts].mode` |
| `JobSource` | Claim, heartbeat, progress, complete, fail | `http` (API interna), `inproc` (desarrollo monolítico y pruebas) | `[jobs].source` |
| `ResourceGate` | Un modelo pesado a la vez, `try_acquire`, descarga | `semaphore` (tokio), `nvml` (opcional), `noop` | `[resources].gate` |

#### TwIL vs Qwen detrás del mismo puerto

`CodeGenerator` no sabe qué modelo hay. Lo que cambia entre modelos es un **`ModelProfile`** (datos, no código):

| Campo | Ejemplo |
|---|---|
| `id` | `qwen3-8b-commercial`, `seed-coder-8b`, `twil-8b-nc` |
| `backend` | Rol de `LlmBackend` que lo sirve (puede ser distinto servidor/puerto) |
| `gguf` / `modelo` | Nombre y SHA-256 (de `models.lock`, doc 08) |
| `chat_template` / `stops` | Plantilla y tokens de parada propios |
| `thinking` | `Off`, `On`, `Budget{max_tokens, on_exceed}` (TwIL emite `<think>`, se usa `enable_thinking=false` o presupuesto bajo) |
| `grammar` | Si soporta gramática/JSON Schema (todos, pero TwIL no está evaluado en JSON estructurado: se mide) |
| `temperature`, `top_p`, `ctx` | Valores por rol (0.2-0.4 estructura, hasta 0.7 solo título) |
| `license` | `Apache2`, `MIT`, `NonCommercial` |
| `capability` | Etiqueta de capacidad que anuncia el worker (`llm-8b-commercial`, `llm-twil-nc`) |

Elegir TwIL o Qwen es **cambiar `model_profile`** en la configuración; los prompts, el esquema, el validador y el bucle de autocorrección son los mismos. Sirve igual para A/B en el banco de pruebas (doc 08: `ferimenty-bench` carga la misma lista de perfiles).

Guarda de licencia (doc 03, 2.2): al arrancar, `ferimenty-ai-config` y `ferimenty-config` rechazan cualquier perfil con `license = NonCommercial` si `FERIMENTY_ENV=production`; además un job solo se asigna a un worker `llm-twil-nc` si `allow_nc = true` (proyectos del dueño). Hay un test de CI que comprueba ambas.

### 5.2 Backend

| Puerto | Responsabilidad | Adaptadores | Se elige por |
|---|---|---|---|
| `ProjectRepository`, `UserRepository`, `UsageStore`, `EventStore`, `ReportRepository` | Persistencia; escrituras por campo y con `version`. `ReportRepository` (05 §3.19): denuncias, avisos DMCA, casos de menores y abuso de voz, sin contenido denunciado; incluye operaciones de bloqueo de voz, `correos_bloqueados` / `huellas_bloqueadas` (05 §3.23-3.24) y strikes. **`LegalDocumentRepository`** (`documentos_legales`, `cambios_documentos`, 05 §3.20/§3.22) y **`AcceptanceRepository`** (`aceptaciones`, 05 §3.21): este último es de **solo insertar y leer** (no tiene `update` ni `delete` en el trait; la purga por vencimiento es un método de un puerto aparte, `AcceptanceRetention`, con otra credencial); calcula `seq` y la cadena de hashes, `verificar_cadena`, `exportar` y `constancia`. Servicios de aplicación: `AcceptanceService` (valida versión y hash contra el catálogo vigente, escribe en la misma transacción que el alta o la subida de voz), `LegalChangeService` (campañas de aviso y puerta de reaceptación) | `mongo`, `memory` (pruebas) | `[db].adapter` |
| `JobQueue` | Encolar, claim, lease, reaper, aging, estadísticas | `mongo`, `memory` | `[queue].adapter` |
| `Mailer` | Enviar correos por **API HTTPS**: código de acceso (A2F), verificación, recuperación, video listo, fallo, aviso de cambios legales (`aviso_legal`). El proveedor se decide en otro documento: el puerto lo aísla | `http-<proveedor>` (un adaptador por proveedor, intercambiables por configuración), `log` (escribe el correo en logs, solo desarrollo; prohibido con `FERIMENTY_ENV=production`, 06 COR-07), `memory` (pruebas). **Composición** (doc 10 §4.4): decorador `MailerConPrimarioYRespaldo` (Resend primario + Brevo/SES de respaldo) con `circuito` por proveedor, `capacidad()` (cuota restante), contador diario en Mongo y cola de correos con prioridad (`a2f` 0, `verificacion`/`recuperacion` 1, `aviso` 2, `anuncio` 3, **`aviso_legal` 3**: baja, en lotes escalonados con presupuesto propio y tope diario de ~30 %; sube a 2 si faltan menos de 7 días para su `entra_en_vigor` para no quedar sin avisar a tiempo, doc 10 §4.4), reserva diaria del 40 % para códigos de acceso y caducidad de 10 min del código; si ningún proveedor responde, el login **falla cerrado** | `[mail].adapter` (primario) y `[mail].fallback` |
| `ObjectStore` | Guardar/servir artefactos con Range | `fs`, `s3` (opcional), `memory` | `[storage].adapter` |
| `PasswordHasher`, `OtpService`, `TotpService` | Hash argon2id; generación y verificación de códigos de un solo uso (A2F por correo); TOTP solo como factor extra del admin | `argon2`, `otp-hmac`, `totp`, `fake` (parámetros rápidos en pruebas) | `[auth]` |
| `Clock`, `IdGenerator` | Determinismo | `system`, `fixed` | siempre inyectados |

### 5.3 Cómo se elige por configuración y perfil

Capas de configuración (la última gana): valores por defecto del código < archivo de **perfil** (`deploy/profiles/<perfil>.toml`) < variables `FERIMENTY_*` < secretos por archivo (`FERIMENTY_*_FILE`, Docker secrets). Todo se valida al arrancar con error claro y salida inmediata (*fail fast*).

| Perfil | Dónde | LLM | TTS / alineación | Captura / ffmpeg | Cola y datos |
|---|---|---|---|---|---|
| `dev-mac` | Mac del dueño, **solo desarrollo y pruebas** | llama-server **nativo** (Metal) | Pocket + cascada de alineación | Docker o nativo | Compose sin servicio `llm`; el worker nativo apunta al backend publicado solo en `127.0.0.1` por un *override* de desarrollo; **mismo mTLS** con una raíz de desarrollo (`make pki-dev`) |
| `vps-cpu` | **Producción: todo en un solo VPS** | `llm` en Docker (CPU), modelo 4B | En `ai-worker-media` | `ai-worker-media` (sin red) | Workers con `fs` compartido; mTLS obligatorio |
| `ci` | Pruebas | `fake` | `fake` | `fake` o Chromium real en imagen fija | `memory` o Mongo efímero (con TLS; los `fake` en memoria no abren red) |
| `bench` | Doc 08 | Perfiles a medir | Idem | Idem | `inproc` |

Ejemplo ilustrativo de un perfil de worker (sin valores definitivos). El mismo perfil serviría para un worker en otro host: solo cambiaría `base_url`.

```toml
# deploy/profiles/vps-cpu.llm.toml
[worker]
id = "worker-llm-1"
capabilities = ["llm-4b", "code-llm"]
queues = ["script", "plan", "scenes"]

[jobs]
source = "http"
base_url = "https://backend:8443/internal/v1"   # solo https; nombre DNS del servicio en la red Docker
token_file = "/run/secrets/worker_token"

[tls]                                            # obligatorio: sin esta seccion el worker no arranca
cert_file = "/run/tls/cert.pem"                  # certificado del worker (CA interna, 24-72 h, renovado)
key_file  = "/run/tls/key.pem"
ca_file   = "/run/tls/ca-bundle.pem"             # raiz de la CA interna
server_identity = "urn:ferimenty:svc:backend"    # identidad exigida al servidor

[roles.script_writer]  model_profile = "qwen3-4b-instruct"
[roles.critic]         model_profile = "qwen3-4b-instruct"
[roles.code_generator] model_profile = "qwen3-4b-instruct"

[llm.backend.default] base_url = "https://llm:8443/v1"
[capture]   adapter = "chromium-local"
[artifacts] mode = "fs-compartido"
```

Mecánica: cada `bin` tiene un módulo de **fábricas** (`build_code_generator(cfg) -> Arc<dyn CodeGenerator>`) con un `match` sobre el nombre del adaptador. Los adaptadores pesados o específicos de plataforma van detrás de *features* de Cargo (`whisper`, `s3`, `cuda`) para que cada imagen contenga solo lo necesario y compile en `arm64` y `amd64` sin dependencias imposibles.

## 6. Contratos REST

### 6.1 Convenciones

- JSON UTF-8, prefijo `/api/v1` (público) y `/internal/v1` (workers). Versionado por ruta; los cambios incompatibles crean `/v2`.
- Errores `application/problem+json` (RFC 7807) con `code` estable (`QUOTA_EXCEEDED`, `STAGE_RUNNING`, `INVALID_TRANSITION`, `SCHEMA_INVALID`, `LEASE_LOST`...), `request_id` y, si aplica, `retry_after`.
- Autenticación del front: **contraseña (Argon2id) + código de un solo uso enviado al correo (A2F), el mismo flujo para todos los usuarios**; cookie de sesión opaca (HttpOnly, Secure, SameSite=Lax) + token CSRF en cabecera para métodos que modifican. Autenticación de workers: **mTLS obligatorio** (identidad del certificado) más `Authorization: Bearer <token de worker>` rotable por worker.
- Transporte: todo el tráfico va por TLS; entre servicios, mTLS con la CA interna (1.2). El backend solo escucha en HTTPS.
- Concurrencia: `ETag`/`If-Match` en `PATCH`; `Idempotency-Key` en `POST` que crean trabajo; paginación por cursor.
- Los ids de proyecto no son slugs adivinables (UUID/ObjectId) y toda ruta comprueba propiedad (corrige el `/media` público del original, doc 01 sec. 8.8).

### 6.2 API pública (backend)

| Grupo | Método y ruta | Descripción |
|---|---|---|
| Salud | `GET /healthz`, `GET /readyz` | Vivo / listo (Mongo y cola accesibles) |
| Cuenta | `POST /auth/register` `{correo, usuario, contrasena, idioma, mayoria_declarada: true, aceptaciones: [{codigo, version, sha256}]}` (los 8 documentos del alta, 06 ACE-01), `POST /auth/verify-email`, `POST /auth/login` `{correo, contrasena}` -> `{desafio_id}`, `POST /auth/login/verify` `{desafio_id, codigo}`, `POST /auth/login/resend` `{desafio_id}`, `POST /auth/logout`, `POST /auth/password/forgot`, `POST /auth/password/reset` | Registro con contraseña y correo verificado, **casilla 18+ y aceptación de la versión vigente exacta de cada documento** (si falta alguna o el `sha256` no coincide: `409 LEGAL_VERSION_STALE` con los documentos vigentes, o `400` si falta la casilla 18+; no se crea nada en ningún caso); login en dos pasos con código de un solo uso enviado al correo; recuperación. Misma forma de respuesta exista o no la cuenta y sea quien sea (06 AUT-06, ADM-02). Una cuenta en `suspendido_menor` (05 §3.1, doc 13) **rechaza el login con la misma respuesta genérica** (sin revelar el motivo); un correo de `correos_bloqueados` (HMAC, 05 §3.23) recibe la respuesta de registro normal y no se crea cuenta (EDAD-04). Sesión: usuarios 14 días absolutos y 24 h de inactividad; admin 8 h y 60 min (06 AUT-03, ADM-09) |
| Perfil | `GET /me`, `PATCH /me`, `DELETE /me`, `GET /me/quota`, `GET /me/exportacion` (incluye `legal/`: aceptaciones, constancia y textos aceptados) | Solo correo y nombre de usuario (decisión del README); cuota y uso |
| Voces | `POST /voices` (muestra + `atestacion {texto_version, sha256, idioma, aceptada: true, declaraciones[5]}`), `GET /voices` (devuelve las voces `incluida` activas y las `propia` del usuario, cada una con `tipo`, `estado` y, si está `bloqueada`, `caso_id`; las incluidas traen genero, idioma, URL de la muestra de 10 s y atribución), `DELETE /voices/{id}` (solo `propia`), `POST /voices/{id}/counter-notice` `{texto <= 1500, declaracion}` (contranotificación del usuario subidor; no restablece nada por sí sola, doc 13 §8.5) | Muestra de 20-30 s, embedding cacheado, consentimiento y **atestación registrados en CADA subida** (`409 LEGAL_VERSION_STALE` si el texto cambió; `409 VOICE_LIMIT` al pasar de **3 voces propias** (las `incluida` no cuentan); `409 VOICE_SAMPLE_BLOCKED` si el SHA-256 de la muestra está en `huellas_bloqueadas`; `423 VOICE_BLOCKED` al usar una voz `bloqueada` por denuncia, también en `POST /projects/{id}/voice`). `VozRef` del puerto `SpeechSynthesizer` es el enum `Incluida(id) \| Propia(id)` (doc 12 §3.4). Denuncia de una voz: `POST /reports` (MOD-01), sin sesión. Evento SSE `voice.blocked` (§6.4) |
| Legal | `GET /legal/documentos?idioma=` (**público**), `GET /legal/documentos/{codigo}/{version}?idioma=` (**público**; texto exacto + `sha256`), `GET /me/legal/pendientes`, `POST /me/aceptaciones` `{cambio_id, items:[{codigo, version, sha256, idioma}]}` (reaceptación por clic), `POST /me/legal/avisos/{cambio_id}/visto`, `GET /me/aceptaciones` (historial paginado), `GET /me/aceptaciones/constancia?formato=txt\|pdf` | Documentos vigentes y anunciados (con `vigente_desde`, `tipo_cambio`, `resumen_cambios`); el servidor acepta solo la versión vigente exacta (`409 LEGAL_VERSION_STALE`) y cada fila lleva la cadena de hashes; la **constancia** (texto UTF-8 en el MVP, PDF simple generado en servidor) lista cada documento, versión, hash, idioma, acción, fecha UTC y la huella final de la cadena, con instrucciones para verificar los hashes y, si está activa, la firma; se genera al momento y no se guarda. El banner usa `pendientes`. Con `reaceptacion` pendiente vencida, las rutas de generación y de uso de voz responden `403 LEGAL_REACCEPT_REQUIRED` (modo restringido: exportar, descargar, borrar y cerrar sesión siguen disponibles) |
| Reportes (público, sin sesión) | `POST /reports` `{tipo, relacion, motivo_codigo, objetivo, contacto?, descripcion?, buena_fe: true}`, `GET /reports/{id}?token=` | Denuncia de contenido, derechos de autor, menor o abuso de voz (`/reportar`, MOD-01); respuesta idéntica exista o no el objeto, rate limit propio (PRX-04), sin IP ni contenido denunciado. El `token` (devuelto al crear, de un solo uso para consulta) permite ver solo el estado del caso a quien dejó contacto. Una denuncia de voz con objetivo identificable **bloquea la voz automáticamente** (`estado = bloqueada`, doc 13 §8.4) |
| Catálogos | `GET /catalogs/styles`, `/tones`, `/restrictions`, `/templates` | Presets heredados y plantillas de escena |
| Proyectos | `POST /projects`, `GET /projects`, `GET /projects/{id}`, `PATCH /projects/{id}`, `DELETE /projects/{id}` | CRUD; `DELETE` con `409` si hay etapa activa |
| Guion | `POST /projects/{id}/script/generate`, `GET /projects/{id}/script/versions`, `POST /projects/{id}/script/approve` `{version}`, `POST /projects/{id}/script/reopen` | Ciclo escritor-crítico y aprobación humana |
| Etapas | `POST /projects/{id}/voice`, `/plan`, `/scenes`, `/assemble`, `/run-all` | Encolan la etapa (202) con `Idempotency-Key`; `run-all` encadena respetando el checkpoint de aprobación |
| Escenas | `GET /projects/{id}/scenes`, `GET .../scenes/{n}`, `PATCH .../scenes/{n}` (slots, plantilla), `POST .../scenes/{n}/regenerate` `{modo, indicacion?}`, `POST .../scenes/{n}/restore` `{version}` | Editor y regeneración |
| Control | `POST /projects/{id}/cancel`, `POST /projects/{id}/stages/{run}/cancel`, `POST /projects/{id}/stages/{run}/retry` | Cancelar, reintentar (nueva generación) |
| Estado | `GET /projects/{id}/stages`, `GET /projects/{id}/queue` (posición y ETA) | Consulta puntual (sustituye al polling) |
| Progreso | `GET /projects/{id}/events` (SSE), `GET /events` (SSE de todos los proyectos del usuario) | Ver 6.4 |
| Artefactos | `GET /artifacts/{id}` (Range), `GET /projects/{id}/renders`, `GET /projects/{id}/png.zip` | Descarga autenticada; PNG sueltos y video |
| Administración | `GET /admin/users`, `PATCH /admin/users/{id}` (bloqueo, cuota), `GET /admin/queues`, `GET /admin/jobs?estado=dead`, `POST /admin/jobs/{id}/requeue`, `GET /admin/workers`, `POST /admin/workers/{id}/quarantine`, `POST /admin/legal/documentos` (publica una versión; recalcula el hash), `POST /admin/legal/cambios` (programa el aviso y la entrada en vigor), `GET /admin/legal/cambios/{id}` (conteos agregados: enviados, vistos, reaceptados, pendientes; **sin** listar usuarios), `POST /admin/legal/cambios/{id}/cancelar`, `GET /admin/reports`, `GET /admin/reports/{id}`, `POST /admin/reports/{id}/minor/decision` `{decision: borrar\|revertir, motivo}`, `POST /admin/reports/{id}/resolve`, `POST /admin/voices/{id}/block`, `POST /admin/voices/{id}/restore`, `POST /admin/videos/{id}/hold`, `POST /admin/videos/{id}/release`, `POST /admin/blocklist/email/remove` (todas con `motivo`, auditadas; los casos `menor` exigen sesión elevada; ninguna ruta devuelve audio, MOD-03) | Solo rol admin (mismo login y mismo paso 2 que todos; factor extra invisible, doc 06 ADM-05) |

**Tareas del planificador** (tarea con lease de líder en `back`, 05 §9.1): recolector de caducidad de voces `propia` (180 días), expiración de `correos_bloqueados` y `huellas_bloqueadas` (TTL, 24 meses), **tope de 72 h de `suspendido_menor`** (al vencer, borrado inmediato salvo reversión explícita), recolector de contacto y contranotificación de `reportes`, y liberación o borrado de videos `retenido` al cerrar el caso (tope de 60 días). Todas auditadas; el puerto `ReportRepository` expone las operaciones de bloqueo y de strikes (doc 13 §8.9). Los hitos que las implementan están en §10.1 (M8).

### 6.3 API interna para workers (pull)

| Método y ruta | Cuerpo / respuesta | Notas |
|---|---|---|
| `POST /internal/v1/workers/register` | `{worker_id, version, capacidades[], colas[], plataforma}` -> `{config_remota, protocolo}` | Idempotente; el backend registra versión de protocolo y rechaza incompatibles |
| `POST /internal/v1/jobs/claim` | `{worker_id, capacidades[], colas[], espera_max_s}` -> `200 {job, lease}` o `204` | Long-poll |
| `POST /internal/v1/jobs/{id}/heartbeat` | `{epoch, progreso?, tok_s?, recursos?}` -> `{expira_en, cancel_requested}` | Cada 15 s |
| `POST /internal/v1/jobs/{id}/progress` | `{epoch, paso, total, mensaje, item?}` | Alimenta SSE |
| `PUT /internal/v1/artifacts/{hash}` | Binario por trozos con `Content-Range` | Modo `subida`; verifica SHA-256 y tamaño |
| `POST /internal/v1/jobs/{id}/complete` | `{epoch, artefactos[], metricas, warnings[], parcial?}` | Idempotente; el backend valida el esquema |
| `POST /internal/v1/jobs/{id}/fail` | `{epoch, error:{codigo, clase, retryable, mensaje}}` | Decide reintento o dead-letter |
| `POST /internal/v1/workers/{id}/drain` | - | El worker anuncia apagado: libera leases sin consumir intentos |

Las estructuras viven en `ferimenty-contract` con un campo `protocolo` (semver); la validación de resultados usa los JSON Schema de ese crate.

Puerto de gestión del worker (solo red interna, mTLS): `GET /healthz`, `GET /readyz` (modelo cargado, Chromium listo), `GET /v1/capabilities`, `GET /metrics`, `POST /v1/admin/drain`, `POST /v1/scenes/validate` y `POST /v1/html/sanitize` (el backend puede revalidar defensivamente lo que recibe).

### 6.4 SSE en lugar de polling

- `GET /api/v1/projects/{id}/events` con `Accept: text/event-stream`; autenticación por la cookie (el `EventSource` del navegador no admite cabeceras).
- Cada mensaje: `id: <seq>`, `event: <tipo>`, `data: {...}`. Al reconectar, el navegador reenvía `Last-Event-ID` y el backend reenvía lo perdido desde la colección `events` (retención 14-30 días por TTL; un `snapshot` inicial si el `seq` pedido ya no existe).
- Tipos de evento:

| Evento | Datos principales |
|---|---|
| `snapshot` | Hito, `StageRun` activos, cola y ETA |
| `stage.queued`, `stage.started`, `stage.retrying`, `stage.completed`, `stage.failed`, `stage.canceling`, `stage.canceled` | `run_id`, etapa, generación, intentos, `warnings` |
| `progress` | `paso`, `total`, `item`, `mensaje`, `tok_s` |
| `scene.ready`, `scene.fallback`, `scene.invalidated` | `n`, `version`, miniatura (id de artefacto), origen (`llm` o `respaldo`) |
| `queue.position` | Posición, ETA, causa de espera |
| `project.state_changed` | Hito anterior y nuevo |
| `voice.blocked` | `voz_id`, `caso_id` (la voz de un proyecto fue bloqueada por una denuncia; el front muestra "audio bloqueado por una denuncia (caso X)") |
| `quota.warning` | Uso y umbral |
| `heartbeat` | Comentario `:` cada 15 s para mantener la conexión |

- Detrás del proxy: sin *buffering* (`flush_interval -1` en Caddy), tiempos de espera largos, `Cache-Control: no-store`, compresión desactivada para este *path*. HTTP/2 elimina el límite de 6 conexiones por dominio; `GET /events` multiplexa los proyectos del usuario para no abrir una conexión por proyecto.
- El front mantiene un `GET /projects/{id}/stages` como respaldo si SSE no está disponible.

## 7. Errores y observabilidad

### 7.1 Estrategia de errores

- **Taxonomía** (en `domain`, `thiserror`): `Validation`, `InvalidTransition`, `NotFound`, `Conflict` (versión, generación, lease), `Forbidden`, `QuotaExceeded`, `Transient` (dependencia caída, timeout), `Permanent` (entrada imposible), `ResourceBusy`/`OutOfMemory`, `LicenseViolation`, `Internal`.
- Cada capa tiene su enum y traduce en la frontera: el adaptador convierte errores de `mongodb`/`reqwest`/`ffmpeg` a errores del puerto; el adaptador HTTP convierte a `problem+json`. Nada de `unwrap` en caminos de producción; `anyhow` solo en los `bin`.
- Cada error lleva `retryable: bool` y `clase`; el coordinador usa ese dato para decidir reintento, dead-letter o fallo inmediato.
- **Defensas ante el LLM** (heredadas del código original, doc 01): quitar `<think>`, cercas de código y `[sonido: ...]`; validar siempre contra esquema (`ValidacionEsquemaError`, que el original nunca lanzaba); límites de tamaño y de nodos; validar el número de escenas en `[min, max]`.
- **Defensa de contenido no confiable**: sanitizador de lista blanca (doc 02, 6.3) en `ai-domain`; Chromium con CSP, sin red, usuario sin privilegios y límites de CPU/RAM/tiempo; el backend revalida los artefactos (tipo, tamaño, hash) y no sirve HTML generado a los usuarios, solo PNG/MP4.
- **Degradación elegante**: LLM no disponible -> el job espera con ETA (no se pierde); alineador principal falla -> cascada; escena inválida -> plantilla de respaldo; sin workers -> el proyecto sigue en cola y el usuario ve un aviso, no un error.
- Mensajes al usuario: código estable + texto localizado (español), sin volcar trazas; el detalle va a logs con `request_id`.

### 7.2 Observabilidad

| Aspecto | Propuesta |
|---|---|
| Logs | `tracing` con salida JSON a stdout (Docker los recoge); campos: `request_id`, `usuario_id` (hash), `proyecto_id`, `job_id`, `worker_id`, `etapa`, `generacion`. Nunca contraseñas, tokens ni texto íntegro del guion en niveles info |
| Trazas | Opcional OpenTelemetry (OTLP) con *span* por job y por llamada al LLM/Chromium/ffmpeg; propagación de `traceparent` en la API interna |
| Métricas | `/metrics` Prometheus en backend y workers (solo red interna): profundidad de cola por `queue`/`prio`, espera en cola (histograma), duración por etapa, tok/s, tokens por escena, `valid_html@0` y `@2`, % de escenas con respaldo, leases vencidos, reintentos, dead letters, cuarentenas, RAM de Chromium, conexiones SSE, uso de cuota |
| Salud | `healthz` (proceso vivo) y `readyz` (dependencias) por servicio, usados por los *healthchecks* de Docker |
| Auditoría | Colección `audit` (inicio de sesión, A2F, cambios de cuenta, subida de voz y consentimiento, acciones de admin) con retención propia |
| Alertas (perfil `obs`) | Prometheus + Alertmanager o simplemente un contenedor opcional con Grafana: cola > umbral, ETA > umbral, dead letters > 0, ningún worker vivo, disco > 80 %, tasa de respaldo > 20 % |
| Informes de calidad | Los resultados `scene.fallback` y los parches exitosos se guardan (sin datos personales) como corpus de few-shot, como pide el doc 02 (6.5) |

## 8. docker-compose conceptual

Esquema, no un archivo definitivo. Imágenes fijadas por *digest*, multi-arquitectura con `docker buildx`. **Ningún servicio escucha en HTTP plano ni se conecta en claro**: todo expone TLS y exige el certificado del par (mTLS) salvo el borde público del proxy (certificado de Let's Encrypt).

```yaml
# deploy/compose.yml  (conceptual)
name: ferimenty

networks:
  edge:   {}                     # proxy: unica con puertos publicados (y salida para ACME)
  app:    { internal: true }     # proxy <-> front <-> backend <-> workers, solo mTLS
  data:   { internal: true }     # backend <-> mongo, TLS requerido
  llm:    { internal: true }     # ai-worker-llm <-> llm, mTLS
  pki:    { internal: true }     # todos los servicios <-> pki (solo para pedir/renovar certificados)
  egress: {}                     # solo backend: API de correo por HTTPS (salida filtrada por dominio)

volumes: { mongo-data: {}, storage: {}, models: {}, caddy-data: {}, caddy-config: {}, pki-data: {} }

x-tls-agent: &tls-agent        # plantilla (conceptual; en el compose real las variables de cada servicio se fusionan con estas)
  environment:
    STEP_CA_URL: https://pki:9000
    STEP_ROOT: /run/tls/root.crt            # raiz publica de la CA interna (montada de solo lectura)
    CERT_TTL: 72h                           # renovacion automatica al 66 % de la vida
    # el token de aprovisionamiento es de un solo uso y se entrega como secret
  tmpfs: ["/run/tls:size=1m,mode=0700"]     # claves privadas solo en memoria

services:
  pki:
    image: smallstep/step-ca            # CA intermedia; la raiz esta fuera del VPS (solo su certificado publico)
    networks: [pki]
    secrets: [pki_intermediate_key, pki_password]
    volumes: [pki-data:/home/step]
    read_only: true
    cap_drop: [ALL]
    mem_limit: 64m
    healthcheck: { test: ["CMD", "step", "ca", "health", "--ca-url", "https://localhost:9000", "--root", "/home/step/certs/root_ca.crt"], interval: 30s }

  proxy:
    image: caddy:2          # digest fijado
    <<: *tls-agent
    ports: ["80:80", "443:443"]     # 80 solo reto ACME y redireccion a 443; nunca contenido
    networks: [edge, app, pki]
    volumes: [caddy-data:/data, caddy-config:/config, ./Caddyfile:/etc/caddy/Caddyfile:ro]
    # Caddyfile: certificado publico por ACME (Let's Encrypt); upstreams siempre https:// con
    # tls_trusted_ca_certs <raiz interna> + client_auth (certificado del proxy); sin "tls_insecure_skip_verify"
    read_only: true
    cap_drop: [ALL]
    cap_add: [NET_BIND_SERVICE]
    mem_limit: 128m
    healthcheck: { test: ["CMD", "caddy", "version"], interval: 30s }

  front:
    image: ferimenty/front       # servidor estatico minimo, solo TLS con client_auth (acepta solo la identidad proxy)
    <<: *tls-agent
    networks: [app, pki]
    read_only: true
    mem_limit: 64m
    healthcheck: { test: ["CMD", "/app/healthcheck", "--tls"], interval: 30s }

  backend:
    image: ferimenty/backend
    <<: *tls-agent
    networks: [app, data, egress, pki]
    environment: { FERIMENTY_PROFILE: vps-cpu, FERIMENTY_ENV: production }
    secrets: [mongo_user_password, mail_api_key, session_key, otp_hmac_key, worker_tokens]
    volumes: [storage:/data/storage]
    depends_on: { mongo: { condition: service_healthy } }
    mem_limit: 512m
    cpus: 1.0
    read_only: true
    tmpfs: [/tmp]
    healthcheck: { test: ["CMD", "/app/backend", "healthcheck"], interval: 15s, retries: 3, start_period: 20s }   # healthcheck por mTLS

  mongo:
    image: mongo:7           # arm64 y amd64
    <<: *tls-agent
    command: ["--replSet", "rs0", "--wiredTigerCacheSizeGB", "1", "--bind_ip", "0.0.0.0",
              "--tlsMode", "requireTLS", "--tlsCertificateKeyFile", "/run/tls/mongo.pem",
              "--tlsCAFile", "/run/tls/ca-bundle.pem", "--tlsClusterFile", "/run/tls/mongo.pem",
              "--auth"]       # sin --tlsAllowConnectionsWithoutCertificates: el cliente DEBE presentar certificado
    networks: [data, pki]
    volumes: [mongo-data:/data/db]
    oom_score_adj: -500
    mem_limit: 2g
    healthcheck: { test: ["CMD", "mongosh", "--tls", "--tlsCAFile", "/run/tls/ca-bundle.pem", "--tlsCertificateKeyFile", "/run/tls/mongo.pem", "--quiet", "--eval", "db.hello().isWritablePrimary"], interval: 15s }
    # un init one-shot ejecuta rs.initiate() (por TLS) y crea usuarios con minimo privilegio
    # la rotacion de certificados usa el comando rotateCertificates, sin reiniciar

  llm:                         # un sidecar TLS (tls-llm) delante de llama-server exige certificado de cliente
    profiles: [vps-cpu]
    image: ferimenty/llama-server    # llama.cpp compilado para la arquitectura; escucha solo en localhost del pod/red privada del sidecar
    networks: [llm]
    volumes: [models:/models:ro]
    command: ["--model", "/models/qwen3-4b-instruct-q4_k_m.gguf", "--parallel", "2", "--cache-reuse", "256", "--mlock", "--host", "127.0.0.1"]
    mem_limit: 6g
    healthcheck: { test: ["CMD", "curl", "-f", "http://127.0.0.1:8080/health"], interval: 20s, start_period: 90s }   # solo loopback del propio contenedor

  tls-llm:                     # sidecar: termina mTLS y reenvia a llama-server por loopback (comparten namespace de red)
    profiles: [vps-cpu]
    image: ferimenty/tls-sidecar
    <<: *tls-agent
    network_mode: "service:llm"  # el trafico llm <-> sidecar nunca sale del namespace del contenedor (no es red)
    mem_limit: 32m

  ai-worker-llm:
    image: ferimenty/ai-worker
    <<: *tls-agent
    profiles: [vps-cpu]
    networks: [app, llm, pki]
    environment: { FERIMENTY_PROFILE: vps-cpu.llm }
    secrets: [worker_token]
    depends_on: { llm: { condition: service_healthy }, backend: { condition: service_healthy } }
    mem_limit: 384m
    healthcheck: { test: ["CMD", "/app/worker", "healthcheck"], interval: 15s }

  ai-worker-media:             # TTS, alineacion, Chromium, ffmpeg
    image: ferimenty/ai-worker-media     # incluye Chromium y ffmpeg con libass, versiones fijas
    <<: *tls-agent
    networks: [app, pki]        # interna: sin salida a internet; solo habla con backend por mTLS
    environment: { FERIMENTY_PROFILE: vps-cpu.media }
    secrets: [worker_token]
    volumes: [storage:/data/storage, models:/models:ro]
    cap_drop: [ALL]
    security_opt: ["no-new-privileges:true", "seccomp=./chromium-seccomp.json"]
    read_only: true
    tmpfs: ["/tmp:size=512m", "/dev/shm:size=1g"]
    pids_limit: 512
    mem_limit: 3g
    cpus: 3.0
    healthcheck: { test: ["CMD", "/app/worker", "healthcheck"], interval: 15s, start_period: 30s }

  mongo-init: { image: mongo:7, restart: "no", networks: [data, pki] }   # one-shot (conceptual), por TLS

secrets: { mongo_user_password: { file: ./secrets/mongo_user_password }, worker_token: { file: ./secrets/worker_token }, mail_api_key: { file: ./secrets/mail_api_key } }
```

Notas:

- **Redes**: solo `edge` publica puertos. `app`, `data`, `llm` y `pki` son `internal: true` (sin salida). Solo `backend` pertenece a `egress` (API de correo por HTTPS; la salida se filtra por dominio en el cortafuegos del host o con un proxy de salida que no descifra). El proxy usa `edge` también para ACME. Mongo no es alcanzable desde el proxy ni desde los workers. El modelo `llm` solo es alcanzable por `ai-worker-llm`.
- **PKI y certificados**: el contenedor `pki` no publica puertos y solo responde en la red `pki`. Cada servicio recibe un token de aprovisionamiento de un solo uso, pide su certificado al arrancar y lo renueva solo (1.2). Las claves privadas viven en `tmpfs` (nunca en imágenes ni volúmenes). Si `pki` está caído, los certificados vigentes siguen funcionando hasta caducar (24-72 h): alertar mucho antes.
- **Sin atajos**: no hay variable ni perfil que desactive TLS; el linter de CI (06 TLS-06) falla ante `http://` hacia servicios internos, `skip_verify` o `tlsAllowInvalidCertificates`. El `llama-server` solo escucha en loopback y se alcanza únicamente a través del sidecar mTLS.
- **Volúmenes**: `mongo-data` (con copia de seguridad programada), `storage` (PNG, wav, mp4; el backend lo escribe/sirve, `ai-worker-media` lo comparte en modo `fs`), `models` (solo lectura para los consumidores; se rellena con un job de descarga que verifica SHA-256 de `models.lock`; la descarga la hace una tarea con salida HTTPS puntual, nunca un servicio permanente), `pki-data`.
- **Healthchecks**: `start_period` generoso en `llm` y `media` (carga de modelo/Chromium); `depends_on: condition: service_healthy`. Todos los healthchecks usan TLS (o el loopback del propio contenedor). `readyz` solo es verde con el modelo cargado y Chromium listo.
- **Límites** (de doc 03 sec. 5): proxy 128 MB, pki 64 MB, front 64 MB, backend 512 MB, Mongo 2 GB, worker LLM 384 MB, `llm` 4-6 GB (4B) u 8-9 GB (8B), media 3 GB; total ~14 GB (4B) -> el VPS debe tener 16 GB como mínimo y mejor 32 GB. Reiniciar con `restart: unless-stopped`; OOM de Chromium no debe afectar a Mongo (`oom_score_adj`).
- **Chromium**: usuario sin privilegios, `cap_drop: ALL`, perfil `seccomp` propio, sin red, `/dev/shm` dimensionado, `--disable-gpu`; si el *sandbox* de Chromium exige permisos que el contenedor no tiene, se usa `--no-sandbox` **solo** con estas capas externas (red cortada, filesystem de solo lectura, HTML ya sanitizado). Es un compromiso conocido: documentarlo en el plan de seguridad (06).
- **Desarrollo en la Mac (perfil `dev-mac`)**: solo para desarrollar y probar. `llama-server` con Metal se ejecuta **fuera de Docker** (Docker en macOS no ve Metal, doc 03 §8.4), gestionado a mano o con `launchd`. El *override* publica el backend solo en `127.0.0.1:8080` y el worker nativo lo alcanza por TLS con la **misma CA** usando una raíz de desarrollo (`make pki-dev`). No existe un perfil de producción en la Mac.
- **Proxy**: HTTPS automático con Let's Encrypt (ACME, 1.2), redirección 80 -> 443, HSTS, CSP restrictiva para el front, límites de cuerpo y de tasa por IP y ruta (login muy restrictivo), `/internal/*` fuera del dominio público (solo para identidades de worker por mTLS), SSE sin *buffering*, `/metrics` nunca expuesto.
- **Portabilidad**: Dockerfiles multi-etapa; compilación nativa por arquitectura en `buildx` (o `cargo-zigbuild`); Debian slim con Chromium y ffmpeg del repositorio (versión fijada por *digest*); crates con C/C++ nativos detrás de *features*.

## 9. Estrategia de pruebas por capa

| Capa | Tipo | Herramientas / enfoque | Qué se asegura |
|---|---|---|---|
| `domain` | Unitarias y de propiedades | `proptest` sobre la máquina de estados y la invalidación; tablas de transiciones; `insta` para snapshots | Ninguna transición ilegal; invalidar y regenerar converge; cuotas y prioridades correctas; sin dependencias de IO |
| `ai-domain` | Unitarias, *golden*, *fuzz* | Esquema de escena con casos válidos/inválidos; compilador `spec -> HTML` por snapshots; `.ass` y `argv` de ffmpeg por snapshots; `cargo-fuzz` y corpus de HTML/SVG maliciosos contra el sanitizador | Determinismo (mismas entradas, mismos bytes); lista blanca sin fugas; correcciones deterministas |
| `app` / `ai-app` | Con *fakes* | `ferimenty-testkit` y `ferimenty-ai-testkit`: reloj falso, cola en memoria, LLM guionizado, TTS de tonos | Orquestación, reintentos con backoff, cancelación, aging, reparto justo, reanudación idempotente, guarda de licencia, ETA |
| Puertos | **Pruebas de conformidad** | Una suite genérica (`fn port_conformance<T: JobQueue>()`) que se ejecuta contra el fake y el real | El fake no miente: mismo comportamiento que Mongo, la API de correo, etc. |
| Adaptadores de salida | Integración con dependencias reales | `testcontainers`: Mongo (claim concurrente, índices, *change stream*, fencing); servidor HTTPS *mock* de la API de correo (con certificado de la CA de pruebas); ffmpeg real con *fixtures*; Chromium real en la imagen fijada (*hash* de PNG estable en dos capturas); LLM con servidor HTTP *mock* grabado + conformidad de gramática | Cada adaptador cumple su puerto contra el servicio real |
| Adaptadores de entrada | HTTP *in-process* | `tower::ServiceExt` sobre el router con `app` y fakes; contrato OpenAPI/`contract` con tests de compatibilidad; SSE: reconexión con `Last-Event-ID` | Códigos y problem+json, CSRF, autorización por propiedad, formato de eventos |
| Protocolo pull | Caos | Matar el worker a mitad de lease, lease vencido + resultado tardío (*fencing*), `complete` duplicado, cancelación durante el LLM, reinicio del backend con jobs activos | No se pierden ni duplican trabajos; el hito es coherente |
| Arquitectura | Reglas | `cargo metadata` + `cargo-deny`; `cargo tree` del dominio sin crates de IO; test de que `NonCommercial` no arranca en producción | Las reglas de dependencia y licencia se cumplen siempre |
| TLS / PKI | Dirigidas (06 TLS-06) | Cada servicio rechaza: sin certificado de cliente, CA ajena, certificado caducado, identidad no permitida, TLS < 1.2; renovación y recarga en caliente sin cortar conexiones; rotación de la intermedia con solapamiento; linter del compose y la configuración (sin `http://` interno ni `skip_verify`); `testssl.sh`/`sslyze` sobre el proxy | Ningún enlace en claro y ninguna identidad suplantable |
| Seguridad | Dirigidas | Autorización horizontal (usuario A no ve proyectos de B), *rate limit*, enumeración de cuentas, login en dos pasos (código por correo: caducidad, intentos, reenvío), path traversal, HTML hostil en Chromium (sin red, sin `script`); `cargo audit` | Superficie del doc 06 |
| Extremo a extremo | `compose` de pruebas | Perfil `ci` (LLM y TTS *fake*, Chromium y ffmpeg reales): crear proyecto -> video; regenerar una escena; cancelar; reanudar | El pipeline completo y el SSE funcionan |
| Rendimiento | Doc 08 | `ferimenty-bench` (`e2e --jobs 1,2,3,5`) en CI nocturno o a demanda; presupuesto de latencia y RAM | Regresiones de velocidad y memoria |
| Calidad del LLM | Evaluación offline | Corpus de 30 momentos (doc 08): `valid_html@0/@2`, legibilidad, tasa de respaldo, por `ModelProfile` | Un cambio de modelo o prompt no empeora la calidad |
| Front | Humo | Playwright sobre el compose `ci`: flujo de alta, SSE, editor, descarga; accesibilidad básica | Que la UI refleje el estado real |

Reglas de CI: `cargo fmt`, `clippy -D warnings`, tests de dominio y aplicación en cada commit; integración con contenedores en cada PR; e2e y *bench* ligeros por la noche; compilación `amd64` y `arm64` en cada *release*.

## 10. Orden de construcción recomendado (hitos)

| Hito | Contenido | Criterio de salida |
|---|---|---|
| **M0 Cimientos** | Monorepo, dos workspaces, `ferimenty-contract`, CI (fmt, clippy, tests, test de arquitectura, `cargo-deny`), imagen base multi-arch, `docker compose` mínimo (pki + proxy + front + Mongo) **ya con mTLS y la CA interna** (`deploy/pki/pki-init`, emisión y renovación por servicio, perfil `dev-mac` con raíz de desarrollo). Primera ronda de `ferimenty-bench` (`env`, `llm`) en la Mac de desarrollo (doc 08) | `compose up` levanta con todos los enlaces por TLS/mTLS (los de prueba de 06 TLS-06 pasan); CI verde con reglas de dependencia; cifras reales de tok/s del 4B |
| **M1 Dominio y puertos** | `ferimenty-domain`: entidades, máquina de hitos, `StageRun`, invalidación, cuotas, presets; `ferimenty-ports`; `ferimenty-testkit` con fakes y suites de conformidad | Tests de propiedades verdes; ninguna dependencia de IO en el dominio |
| **M2 Backend sin IA** | Mongo (replica set), cuentas con contraseña + código por correo (puerto `Mailer` con adaptador `log` y un adaptador HTTPS), **registro con casilla de mayoría de edad 18+ (`terminos.mayoria_declarada`, 06 EDAD-01) y aceptación de los 8 documentos del alta** (catálogo `documentos_legales` con hash, `aceptaciones` append-only con cadena de hashes, páginas públicas `/legal/*`, constancia; 06 ACE-01..ACE-06, 05 §3.20-3.21), sesiones de 14 d / 24 h (usuario) y 8 h / 60 min (admin) (06 AUT-03, ADM-09), CRUD de proyectos, `JobQueue` en Mongo (claim, lease, reaper, backoff, dead-letter, prioridades, vt, cuotas), SSE con `events` y *outbox*, API interna con mTLS, panel mínimo de administración. Un **worker de mentira** (`ai-testkit`) completa jobs | Se crea un proyecto, el worker falso lo procesa, SSE llega y sobrevive a reinicios; pruebas de caos del lease pasan |
| **M3 Worker y protocolo pull** | `ferimenty-ai-worker` con `JobSource` http, heartbeat independiente, cancelación, drain, registro de capacidades, subida de artefactos; perfiles de configuración | Un worker (contenedor del mismo VPS, y en pruebas otro contenedor aparte) ejecuta jobs falsos por mTLS sin puertos entrantes; el contrato `/internal/v1` queda probado como si fuera remoto |
| **M4 Guion real** | `LlmBackend` (llama.cpp y Ollama), `ModelProfile`, `ScriptWriter`/`ScriptCritic`, validación con esquema, reintento con feedback, tope de razonamiento, cola `script` con P0; primer front de listado/proyecto/guion | Ciclo escritor-crítico con Qwen3-4B de extremo a extremo con aprobación humana |
| **M5 Escenas** | `scene.schema.json`, compilador `spec -> HTML`, sanitizador, `SceneCapturer` Chromium con comprobaciones DOM/píxeles, bucle de autocorrección, `CodeGenerator` con `ModelProfile` (Qwen3-8B/Seed-Coder; TwIL solo en `local-nc`), plantillas semilla, cola `scenes` por bloques | `valid_html@2` y legibilidad en el umbral de doc 08 sobre el corpus; PNG deterministas |
| **M6 Voz y primer video** | `SpeechSynthesizer` (Pocket), voces con consentimiento y **atestación en cada subida** (marca de tiempo, versión y hash del texto, hash de la muestra; sin IP; `aceptaciones.accion = voz_subida`; 06 VOZ-01, VOZ-08, VOZ-11), **catálogo con `tipo: incluida\|propia`, las 2 voces incluidas con muestra de 10 s y `VozRef` enum (doc 12 §3.3-3.4; el tope de 3 cuenta solo las propias)**, **aviso visible "generado con IA" y metadatos en audio y video (06 SIN-01 y SIN-02)**, `SubtitleAligner` en cascada (empezando por proporcional), beats, `.ass`, `VideoAssembler`, cola `assemble` | Primer video completo de 60 s de una idea, en la Mac de desarrollo y en un VPS de prueba; las pistas de voz y escenas corren en paralelo y solo el ensamblado espera a ambas |
| **M7 Front completo y edición** | Editor de escenas, regeneración (`reroll`, `corregir`, `plantilla`), versiones, invalidación visible, ensamblado con clips cacheados, descarga de PNG sueltos | Editar una escena no re-renderiza las demás |
| **M8 Operación** | Cuotas blandas y duras, ETA, aging, administración de dead-letters y workers, métricas y alertas (perfil `obs`), copias de seguridad de Mongo, retención, **reportes y moderación (`/reportar` y `POST /reports`, colección `reportes`, bandeja admin auditada, 06 MOD-01..MOD-07)**, **procedimientos de doc 13: menores (`suspendido_menor`, verificación <= 24 h con tope de 72 h, `correos_bloqueados`, EDAD-02/EDAD-04), denuncias de voz (bloqueo automático de la voz, retención de videos, contranotificación, `huellas_bloqueadas`, strikes; VOZ-10) y las rutas `/admin/reports`, `/admin/voices/{id}/block\|restore`, `/admin/videos/{id}/hold\|release`, `/admin/blocklist/email/remove` con sus simulacros**, y **cambios a los documentos** (campañas de aviso, banner, puerta de reaceptación y modo restringido; 06 ACE-07..ACE-09) | Prueba de 10 jobs concurrentes (doc 08) con espera justa y sin pérdidas |
| **M9 Endurecimiento y despliegue** | Plan de seguridad (doc 06) aplicado: **rotación de certificados ensayada** (hoja, intermedia y emergencia), alertas de caducidad, ACME en producción, seccomp, límites; despliegue en un solo VPS; pruebas de corte y reinicio; revisión de licencias (TwIL bloqueado en producción, Pocket TTS) | Checklist de seguridad cumplido (incluidos TLS-01..TLS-10); recuperación tras matar un worker comprobada |
| **M10 Beta cerrada** | Pocos usuarios, observación de métricas reales, ajuste de prompts, plantillas y cuotas; decisión de dimensionamiento del VPS con datos | Sustituidas las estimaciones `[E]` de doc 03 por mediciones `[V]` |

Dependencias entre hitos: M2 y M3 pueden avanzar casi en paralelo tras M1; M4, M5 y M6 son tres líneas independientes una vez estable el protocolo (M3) y pueden repartirse; M7 requiere M5 y M6; M8 y M9 se solapan.

### 10.1 Orden de construcción combinado (web M0-M10 + local L0-L11)

Fuente única del orden. Los criterios de salida de M0-M10 están arriba; los de L0-L11, en doc 11 §14 (que fija su contenido). Las olas son niveles de dependencia: dentro de una ola, los hitos pueden ir en paralelo. Las dependencias de M8 y M9 no estaban explícitas en la tabla anterior; aquí se fijan.

| Ola | Hito | Línea | Nombre | Depende de | Notas |
|---|---|---|---|---|---|
| 1 | **M0** | Web | Cimientos (monorepo, CI, compose con mTLS/CA, primera ronda de benchmarks) | - | Todo lo demás parte de aquí; TLS/mTLS desde el primer `compose up` |
| 2 | **M1** | Web | Dominio y puertos | M0 | |
| 2 | **L0** | Local | Investigación y prueba de concepto MCP (`rmcp`, versión de protocolo, 3 clientes) | M0 | Solo necesita el monorepo y la CI; puede empezar con M1 |
| 3 | **M2** | Web | Backend sin IA (cuentas contraseña + código, `Mailer`, cola, SSE, admin mínimo) | M1 | Incluye la puerta de edad 18+ del registro y **las aceptaciones legales del alta** (`documentos_legales`, `aceptaciones`, `/legal/*`; ACE-01..06) |
| 3 | **M3** | Web | Worker y protocolo pull | M1 (en paralelo con M2; pruebas de integración con M2) | |
| 3 | **L1** | Local | Núcleo agnóstico de modo (`QuotaPolicy`, `AuthService` single-user, entrada directa) | M1 | Refactor incremental: no bloquea el modo web |
| 4 | **M4** | Web | Guion real | M2, M3 | M3 prueba el contrato contra la API interna de M2 |
| 4 | **M5** | Web | Escenas (compilador, sanitizador, Chromium) | M2, M3 | M3 prueba el contrato contra la API interna de M2 |
| 4 | **M6** | Web | Voz y primer video (consentimiento, aviso IA, ensamblado) | M2, M3 | M3 prueba el contrato contra la API interna de M2. Incluye **atestación por subida, tope de 3 propias y las 2 voces incluidas** (doc 12); el bloqueo de voz por denuncia (VOZ-10) llega en M8 y es requisito de salida de M10 |
| 4 | **L2** | Local | Adaptador SQLite y almacenamiento local | L1, M2 | |
| 5 | **L3** | Local | Adaptador MCP v1: herramientas de proyecto, guion, beats y escenas (stdio) | L0, L1, M5 | Voz y ensamblado llegan en L5 |
| 5 | **M7** | Web | Front completo y edición | M5, M6 | |
| 6 | **L4** | Local | Playbook como mentor (recursos y prompts) | L3, M5 | En paralelo con L5 |
| 6 | **L5** | Local | Voz, ensamblado y video completo por MCP | L3, M6 | En paralelo con L4 |
| 6 | **L6** | Local | Transporte HTTP seguro (TLS siempre) y modelo de seguridad local | L3 (inicio); M9 (cierre) | Empezar pronto para no heredar deuda; no se da por cerrado hasta que M9 haya fijado la política TLS/CA |
| 6 | **M8** | Web | Operación (cuotas, métricas, backups, retención, reportes y moderación) | M7 | Se solapa con M9. Incluye **reportes, menores (suspensión, verificación, bloqueo de correo), denuncias de voz con contranotificación y cambios de documentos con reaceptación** (doc 13; ACE-07..09); antes de M10 no hay usuarios reales, así que no se abre la beta sin ellos |
| 6 | **M9** | Web | Endurecimiento y despliegue en un solo VPS (06 completo) | M7 (se solapa con M8) | Salida: checklist de 06 en `[x]` |
| 7 | **L7** | Local | Binario único y perfiles | L2, L3, L5 | |
| 7 | **M10** | Web | Beta cerrada | M8, M9 | Sustituye estimaciones por mediciones |
| 8 | **L8** | Local | Empaquetado multiplataforma | L7 | |
| 8 | **L9** | Local | Benchmarks del modo local | L4, L7 | |
| 8 | **L11** | Local (opcional) | Perfil local-integrado (`openai-compatible`, Ollama) | L7, M4 | |
| 9 | **L10** | Local | Beta local y cierre | L6, L8, L9 | `L6` se añade aquí: no se publica un binario sin el checklist LOC-01..LOC-15 cerrado |

Reglas comunes de los dos modos: toda red va por TLS (en local, también `127.0.0.1`; sin modo HTTP plano) y el registro web exige 18+ (doc 09 §5; en local, la declaración de mayoría de edad del titular de la voz y del usuario va en el texto de consentimiento, doc 11 §3).

## 11. Riesgos y decisiones abiertas de arquitectura

1. **Replica set de un solo nodo**: da transacciones y *change streams*, pero no alta disponibilidad. Aceptable para el inicio; el *sondeo* de eventos es el plan B documentado.
2. **Captura dentro del bucle del LLM**: obliga a que el worker de escenas tenga `render`. Si Chromium vive en un contenedor aparte (`chromium-cdp`), añade latencia y un salto mTLS por escena; medir en M5 y, si pesa, mantenerlo local al contenedor `media`.
3. **Transferencia de artefactos si un worker pasara a otro host**: hoy se comparte volumen; la subida por trozos al backend queda como modo previsto y se probaría entonces con 10 usuarios (PNG y wav son pequeños).
4. **Prioridad de regeneración**: resuelta. Regenerar una escena a mano es P1 y "regenerar todo" es P4 (tabla única en 4.4 = doc 03 §7.1). Validar con el benchmark que el tope de 3 regeneraciones manuales pendientes por usuario es adecuado.
5. **Licencias**: Pocket TTS (CC BY 4.0 vs MIT) y TwIL (no comercial) siguen abiertas (README, doc 03). La arquitectura las aísla en `ModelProfile` y en la guarda de producción, pero la decisión legal está fuera de este documento.
6. **Sistema de memoria propio del LLM del usuario**: pendiente de que lo comparta; puede añadir un puerto (`MemoryStore`) y cambiar el reparto de contexto (`--parallel`). El diseño lo admite sin tocar el dominio.
7. **Un solo VPS es punto único de fallo**: sin alta disponibilidad; mitigado con `restart` automático, leases, reintentos idempotentes y copias de seguridad cifradas fuera del VPS con restauración probada (doc 03 §8, doc 06 DAT-01/02).
8. **Un binario de worker, varios roles**: simplifica el despliegue, pero exige que las capacidades no cargadas no ocupen memoria (cargar modelos bajo demanda y descargarlos con `ResourceGate`). Medir en M3-M6.
9. **La CA interna es un componente crítico nuevo**: si `pki` cae, los certificados vigentes funcionan hasta caducar (24-72 h); si se pierde la clave de la intermedia hay que reemitir todo desde la raíz (guardada offline). Mitigación: alertas de caducidad y de salud de `pki`, ensayo periódico de rotación y copia cifrada de `pki-data` (doc 06 TLS-02, TLS-05).
10. **Dependencia del correo en el login**: proveedor primario Resend (gratis: 100/día) con respaldo Brevo (300/día) o SES (doc 10 §4.5; precios por confirmar); el puerto `Mailer` y sus adaptadores HTTPS lo aíslan y en desarrollo se usan `log` y `memory`. Como el código de acceso viaja por correo y el login es contraseña + código para **todos**, la entregabilidad, la cuota diaria y la latencia del proveedor condicionan el acceso de todos los usuarios (doc 06 COR-01..03, COR-07; volumen en doc 10 §4.3).
