# 14 - Plan de construcción del NÚCLEO de Ferimenty (modo local, un usuario, sin capas extra)

> Estado: plan accionable para varios agentes programadores en paralelo. **Prioridad absoluta del dueño** sobre el orden de 04 §10.1.
> **Conciliación 2026-11-25 (contrato v14).** Las tablas de §1.1 y §1.2 coinciden con `crates/ferimenty-testkit/tests/arch.rs` (comprobado con `cargo test -j2 --locked -p ferimenty-testkit --test arch`, 5 pruebas) y con `cargo metadata`; incluyen los crates de Cloud. Los subcomandos reales del binario son `serve`, `mcp` (alias `mcp-stdio`), `run` y `version`. Los textos de §3 y de los hitos conservan el diseño y el estado de su fecha: la historia de contratos v2 a v14 está en el [índice](README.md#contratos-y-cambios-del-núcleo-local-todos-integrados-en-main) y el estado actual en el [registro de continuidad](continuidad.md#estado-actual-2026-11-25).
> Alcance: el pipeline completo de StoryForge reescrito en Rust hexagonal + front con identidad Zeedatik + imágenes por código (spec JSON/SVG/HTML -> PNG con Chromium headless) + servidor MCP. Un usuario implícito, SQLite + archivos, sin login.
> Fuera del núcleo (sección 9): cuentas, correo, cuotas, legal, cola distribuida, mTLS, workers remotos, Mongo, voz clonada con consentimiento.
> Fuentes: README, 01, 02, 04 (§1-§5, §10.1), 05 (solo nombres de campos), 07, 11, 12 y el código de `_referencia/storyforge`. Este documento **no cambia** los anteriores; donde los reduce lo dice. Lo marcado **[DECIDIDO]** es decisión de este plan (revisable por el dueño); **[VERIFICAR]** debe comprobarse en el hito indicado.

---

## 0. Resumen de decisiones (leer primero)

| # | Decisión | Por qué |
|---|---|---|
| 1 | **Un solo workspace Cargo** en la raíz (`crates/*`), un único binario `ferimenty` con subcomandos (hoy `serve`, `mcp` con alias `mcp-stdio`, `run` y `version`; `doctor`, `probe` y `watch` no se implementaron: el diagnóstico de dependencias lo hace el lanzador del bundle con `--check`). | Sin backend/worker separados (no hay cola distribuida). Los puertos siguen permitiendo separarlos luego. |
| 2 | **Un beat = un "nodo" original = una escena = un audio.** Se conserva el audio **por momento clave** (como el original) y el ensamblado concatena. | Conserva el editor (regenerar audio/escena de un nodo) y la sincronía exacta (duración = largo del WAV). |
| 3 | **Estados del original conservados** (8) + transiciones de retroceso `reopen_from` + `ENSAMBLADO -> ENSAMBLADO`. Etapas secuenciales (guion, segmentar, voz, escenas, ensamblar). | Fidelidad al original; las dos pistas paralelas de 04 §3.2 se difieren (sección 9). |
| 4 | **El LLM de Ferimenty (Ollama) controla las imágenes**: por beat escribe `SceneSpec` JSON (nivel 1) y, opcionalmente, un fragmento SVG acotado (nivel 2); HTML libre (nivel 3) queda detrás de un flag experimental. Código valida, sanea, compila a HTML y captura. | Doc 02 §6. |
| 5 | **MCP = adaptador de entrada** sobre los mismos casos de uso, con dos familias de herramientas: "Ferimenty genera con su LLM" (`run_stage`) y "el LLM del cliente entrega contenido" (`submit_*`). | Doc 11 §2; sirve a un LLM pequeño local y a Claude Desktop. |
| 6 | **Captura PNG: Chromium headless por línea de comandos** (`--screenshot`, `--dump-dom`), no CDP/crate, con `chrome-headless-shell` fijado para pruebas doradas y Brave como alternativa de desarrollo (sección 6.2). | Cero dependencias Rust, determinista, trivial de aislar; CDP (`chromiumoxide`) queda como plan B detrás del mismo puerto. |
| 7 | **TTS real inicial: `say` de macOS** (voz en español preinstalada) + `ffmpeg` para WAV; Pocket TTS y sidecars después (sección 6.4). Alineación inicial: **proporcional** por caracteres. | Hay que poder producir un MP4 real hoy, sin descargar modelos de voz ni caber en 8 GB junto al LLM. |
| 8 | Todo se prueba primero con **adaptadores FAKE deterministas**; los reales se activan por perfil de configuración. | Mac de 8 GB: un solo modelo pesado a la vez (`ResourceGate`). |
| 9 | **Contratos congelados en N0** (sección 3) con versión `CONTRACT_VERSION` (1 en N0, 2 en N2, 3 en N7, 4 con el modo de guion, 5 con formatos nativos y exportaciones, 6 a 14 según el [índice de contratos](README.md#contratos-y-cambios-del-núcleo-local-todos-integrados-en-main); hoy 14); cambios según la sección 4.4. | Permite trabajo paralelo sin pisarse. |

---

## 1. Árbol del workspace (a)

Reducción de 04 §2 y 11 §2: se funden `backend` y `ai`, desaparecen `contract`, `tls`, `internal-api`, `mail`, `auth`, `jobsource`, `mgmt`, `mongo`. `ferimenty-ai-domain` se divide en tres crates puros para poder asignarlos a agentes distintos.

```
ferimenty/
├─ Cargo.toml                    # [workspace] members=["crates/*"]; [workspace.dependencies] con TODAS las dependencias externas (N0)
├─ rust-toolchain.toml           # canal estable fijado
├─ deny.toml  clippy.toml  rustfmt.toml  .gitignore
├─ crates/
│  ├─ ferimenty-domain/          # DOMINIO PURO
│  ├─ ferimenty-ports/           # traits entrantes y salientes
│  ├─ ferimenty-playbook/        # contenido embebido: esquemas, plantillas, estilos, símbolos SVG, prompts, ejemplos
│  ├─ ferimenty-scene/           # lógica pura de escenas: validar, sanear, autocorregir, compilar spec->HTML
│  ├─ ferimenty-render-plan/     # lógica pura de ensamblado: tiempos, grupos de palabras, .ass, argv de ffmpeg
│  ├─ ferimenty-app/             # casos de uso (implementan los traits entrantes), roles LLM, ejecutor de etapas, bus de eventos, ResourceGate
│  ├─ ferimenty-testkit/         # fakes de todos los puertos salientes + suites de conformidad + constructores de datos
│  ├─ ferimenty-config/          # configuración tipada y perfiles
│  ├─ ferimenty-adapter-sqlite/            # SALIDA: ProjectRepository, JobRepository, EventStore
│  ├─ ferimenty-adapter-fs/                # SALIDA: ArtifactStore sobre carpeta de datos
│  ├─ ferimenty-adapter-llm-ollama/        # SALIDA: LlmBackend
│  ├─ ferimenty-adapter-capture-chromium/  # SALIDA: SceneCapturer
│  ├─ ferimenty-adapter-ffmpeg/            # SALIDA: VideoAssembler (+ silencio, ffprobe)
│  ├─ ferimenty-adapter-tts-say/           # SALIDA: SpeechSynthesizer (macOS `say` + ffmpeg)
│  ├─ ferimenty-adapter-tts-http/          # SALIDA: SpeechSynthesizer contra sidecar HTTP local (Pocket/Kokoro/Chatterbox)
│  ├─ ferimenty-adapter-align-proportional/# SALIDA: SubtitleAligner sin ML
│  ├─ ferimenty-adapter-http/              # ENTRADA: axum, API REST, SSE, estáticos del front, /media
│  ├─ ferimenty-adapter-mcp/               # ENTRADA: servidor MCP (rmcp), stdio + HTTP streamable
│  ├─ ferimenty/                           # BINARIO: raíz de composición + CLI (clap)
│  ├─ ferimenty-licensing/                 # formatos y criptografía de licencias (puro; sin red, disco ni reloj)
│  └─ ferimenty-cloud-{core,testkit,adapter-http,adapter-stripe,adapter-mongo}, ferimenty-cloud   # servicio Cloud (docs/contratos/CLOUD-RUST.md)
├─ front/                        # HTML/CSS/JS estáticos (sección 7)
├─ scripts/                      # ci.sh, e2e.sh, check-security.sh, check-doc-links.py, mcp-smoke.mjs, verify-render.py, smoke-*.{py,mjs} (sync-brand.sh vive en front/scripts)
├─ tools/                        # NO versionado salvo tts-sidecar/: browsers/ (chrome-headless-shell), models/
│  └─ tts-sidecar/               # (versionado) servidor HTTP Python mínimo para TTS externo (después de N10)
├─ deploy/                       # Dockerfile, compose.yml, perfiles TOML (solo definidos; sección 5.3)
├─ data/                         # (no versionado) carpeta de datos local por defecto: ferimenty.db, proyectos/<id>/...
└─ docs/
```

### 1.1 Crates: propósito y dependencias permitidas

"Externas" = solo las declaradas en `[workspace.dependencies]` (N0). Cualquier dependencia no listada exige el proceso 4.4.

| Crate | Capa | Propósito | Dependencias internas permitidas | Externas permitidas |
|---|---|---|---|---|
| `ferimenty-domain` | Dominio | Tipos (`Project`, `Beat`, `SceneSpec`...), `PipelineState` y transiciones, hashes de entrada/obsolescencia, catálogos de tonos/restricciones, limpieza de texto de LLM (`llm_text`), errores, eventos, `Clock`/`IdGen` como traits, `CancelToken` | ninguna | `serde`, `serde_json`, `thiserror`, `chrono`, `sha2`, `hex`, `regex`, `unicode-normalization` (NFC en `logic::input`, ENT-1) |
| `ferimenty-ports` | Puertos | Traits salientes y entrantes (sección 3.4-3.5) | `domain` | `async-trait`, `chrono`, `serde`, `serde_json`, `futures-core` |
| `ferimenty-playbook` | Contenido | Archivos embebidos (`include_dir`): `scene.schema.json`, plantillas HTML, `styles/*.json`, símbolos SVG, prompts, ejemplos; API de lectura tipada | `domain` | `include_dir`, `quick-xml`, `serde`, `serde_json`, `regex` |
| `ferimenty-scene` | Lógica pura | `validate_spec`, `sanitize_svg`, `autofix`, `compile_to_html`, límites, métricas de contraste calculadas a partir de tokens, plantilla de respaldo | `domain`, `playbook` | `jsonschema`, `quick-xml`, `minijinja`, `regex`, `sha2`, `serde_json`, `image`, `base64` (capas PNG en memoria) |
| `ferimenty-render-plan` | Lógica pura | Resolución de tiempos por beat, agrupación de palabras, generador `.ass`, planificador de comandos ffmpeg (argv), partes de video, presets y runtime del motor animado (`motion`, contrato v11) | `domain` | `serde_json` |
| `ferimenty-app` | Aplicación | Implementa los traits entrantes; roles LLM (`ScriptWriterRole`, `CriticRole`, `SegmenterRole`, `SceneAuthorRole`); ejecutor de etapas; bus de eventos en memoria; `SemaphoreGate`; bucle de autocorrección | `domain`, `ports`, `playbook`, `scene`, `render-plan` | `tokio`, `tokio-util`, `async-trait`, `tracing`, `futures`, `serde_json` |
| `ferimenty-testkit` | Soporte | `FakeLlm`, `FakeTts`, `FakeAligner`, `FakeCapturer`, `FakeAssembler`, `MemoryRepository`, `MemoryArtifactStore`, `FixedClock`; **suites de conformidad** (macros) por puerto | `domain`, `ports`, `playbook`, `scene` (solo el `FakeCapturer` para pintar PNG con `image`) | `tokio`, `async-trait`, `image`, `tempfile`, `chrono`, `serde_json`, `sha2` |
| `ferimenty-config` | Config | Estructuras TOML + variables `FERIMENTY_*`, perfiles (`fake`, `dev-mac`, `local`), validación *fail fast* | ninguna | `serde`, `toml`, `thiserror` |
| `ferimenty-licensing` | Dominio puro (licencias) | Formatos y criptografía de licencias: licencia `FRL1` y lease premium, ticket `FTK1` y recibo `FTA1`, lista de revocación `FRV1`, conjunto de claves por `kid` firmado por la raíz (`FKS1`), prueba de posesión `FPP1`, JSON canónico (subconjunto de RFC 8785), evaluación pura del estado de una licencia, ciclo de vida del ticket y motor de cuotas Q-01..Q-12 (docs/18 §7 y §9, docs/19 LIC-xx, docs/20 H-03..H-05; contrato en [`contratos/LICENCIAS-FORMATOS.md`](contratos/LICENCIAS-FORMATOS.md)). Sin red, disco ni reloj del sistema: el tiempo entra como parámetro. Lo usarán el cliente (`EntitlementGate`, C5) y el servidor Cloud (C6) | ninguna | `serde`, `serde_json`, `thiserror`, `sha2`, `hex`, `base64`, `ed25519-dalek` (solo `verify_strict`/firma Ed25519, LIC-01; sin `rand`: las claves de producción las genera la ceremonia de llaves y las de prueba salen de semillas fijas) |
| `ferimenty-adapter-sqlite` | Salida | `ProjectRepository`, `JobRepository`, `EventStore` | `domain`, `ports` | `rusqlite` (feature `bundled`), `tokio` (`spawn_blocking`), `serde_json`, `async-trait` |
| `ferimenty-adapter-fs` | Salida | `ArtifactStore` (rutas relativas, escritura atómica, rechazo de `..` y enlaces simbólicos bajo la raíz) | `domain`, `ports` | `tokio`, `sha2`, `async-trait` |
| `ferimenty-adapter-llm-ollama` | Salida | `LlmBackend` por HTTP (`/api/chat`, NDJSON, `format`=JSON Schema, `think`, `keep_alive`) | `domain`, `ports` | `reqwest` (rustls), `tokio`, `serde_json`, `futures`, `async-trait` |
| `ferimenty-adapter-capture-chromium` | Salida | `SceneCapturer` y `MotionCapturer` (contrato v11): lanza Chromium headless (proceso), lee métricas del DOM, captura PNG, métricas de píxeles y secuencias de fotogramas JPEG por seek determinista | `domain`, `ports` | `tokio` (process, net), `image`, `serde_json`, `tempfile`, `sha2`, `async-trait`, `url` (conversión de rutas locales a URL `file:` para X6) |
| `ferimenty-adapter-ffmpeg` | Salida | `VideoAssembler`: ejecuta el plan de `render-plan` (clips desde PNG o desde secuencias de fotogramas); `ffprobe`; silencio | `domain`, `ports`, `render-plan` | `tokio` (process), `serde_json`, `async-trait` |
| `ferimenty-adapter-tts-say` | Salida | `SpeechSynthesizer` con `say` + `ffmpeg` -> WAV 24 kHz mono | `domain`, `ports` | `tokio` (process), `tempfile`, `async-trait` |
| `ferimenty-adapter-tts-http` | Salida | `SpeechSynthesizer` contra sidecar `127.0.0.1` (eSpeak NG) y motor Qwen3-TTS (contrato v14): instalador con hash de pesos y entorno de Python aislado, servicio hijo, voces propias | `domain`, `ports` | `reqwest`, `tokio`, `serde_json`, `async-trait`, `sha2`, `tempfile` (preparación de voces) |
| `ferimenty-adapter-align-proportional` | Salida | `SubtitleAligner` por reparto proporcional a caracteres | `domain`, `ports` | `async-trait` |
| `ferimenty-adapter-http` | Entrada | API REST, SSE, `/media`, servir `front/` | `domain`, `ports` | `axum`, `tower-http`, `tokio`, `tokio-stream`, `serde`, `serde_json` |
| `ferimenty-adapter-mcp` | Entrada | Servidor MCP (herramientas, recursos, prompts) | `domain`, `ports`, `playbook` (solo lectura de recursos), `scene` (solo el catálogo `models_3d`) | `rmcp`, `axum`, `tokio`, `serde`, `serde_json`, `jsonschema`, `image`, `base64`, `getrandom`, `hex`, `subtle`, `tempfile` |
| `ferimenty-transport-tls` | Transporte | Listener TLS de Axum común a macOS y Cloud | — | `axum`, `tokio`, `tokio-rustls` |
| `ferimenty` (bin) | Composición | Lee config, construye adaptadores (reales o fakes del testkit), inyecta `SystemClock`/`RandomIdGen`, arranca HTTPS/HTTP y MCP, CLI | todos los de núcleo local (incl. `transport-tls` y `testkit` como dependencia normal, para el perfil `fake`); ninguno de Cloud | `clap`, `tokio`, `tracing-subscriber`, `chrono` |
| `ferimenty-cloud-core` | Cloud, dominio | Casos de uso y puertos de Cloud: cuentas, sesiones, lista de espera W0, tickets, suscripciones y `billing` | `licensing` | `serde`, `serde_json`, `thiserror`, `async-trait`, `sha2`, `hex`, `base64`, `ed25519-dalek`, `hmac`, `argon2`, `subtle`, `tokio`, `tracing` |
| `ferimenty-cloud-testkit` | Cloud, soporte | Almacén en memoria, reloj, correo y CAPTCHA de prueba; suites de conformidad | `cloud-core`, `licensing` | `async-trait`, `serde_json`, `tokio`, `ed25519-dalek`, `sha2`, `hex` |
| `ferimenty-cloud-adapter-http` | Cloud, entrada | Router Axum de Cloud | `cloud-core`, `cloud-testkit`, `licensing` | `axum`, `serde`, `serde_json`, `tokio`, `ed25519-dalek`, `sha2` |
| `ferimenty-cloud-adapter-stripe` | Cloud, salida | Pagos con Stripe en modo test (REST con `reqwest`, sin SDK) | `cloud-core`, `cloud-testkit` | `reqwest`, `serde`, `serde_json`, `async-trait`, `tokio`, `thiserror` |
| `ferimenty-cloud-adapter-mongo` | Cloud, salida | `DocStore` sobre MongoDB con transacciones | `cloud-core`, `cloud-testkit` | `mongodb`, `serde_json`, `async-trait`, `futures`, `tokio` |
| `ferimenty-cloud` (bin) | Cloud, composición | Servidor de Cloud, desarrollo en loopback y producción con proveedores HTTP y cola de correo SQLite | `cloud-core`, `cloud-adapter-http`, `cloud-adapter-mongo`, `cloud-adapter-stripe`, `licensing`, `transport-tls` | `axum`, `tokio`, `tracing`, `tracing-subscriber`, `ed25519-dalek`, `hex`, `getrandom`, `async-trait`, `serde_json`, `url`, `reqwest`, `rusqlite`, `serde` |

### 1.2 Reglas de dependencia (comprobables)

Las de 04 §2.3, más:

1. `domain`, `scene`, `render-plan` y `playbook` **no usan** tokio, red, procesos ni reloj del sistema (`cargo tree -p ferimenty-domain` no puede listar `tokio`, `reqwest`, `rusqlite`).
2. Un adaptador depende de `domain`+`ports` (y de un crate puro solo si se indica en la tabla); **nunca** de `app` ni de otro adaptador.
3. `app` no depende de ningún adaptador. Solo `ferimenty` (bin) y los `tests/` de integración del bin los conocen.
4. `ferimenty-adapter-mcp` y `ferimenty-adapter-http` solo ven los **traits entrantes** (`Arc<dyn PipelineService>`...), no `app`.
5. Test de arquitectura `crates/ferimenty-testkit/tests/arch.rs` (propietario A) comparte una consulta a `cargo metadata --locked` entre las cinco pruebas y falla ante cualquier arista fuera de la tabla 1.1 (`cargo test -j2 --locked -p ferimenty-testkit --test arch`; sus 5 pruebas comprueban el conjunto exacto de crates, las aristas internas, las dependencias externas, que ningún adaptador dependa de `app` ni de otro adaptador y que los crates puros no arrastren tokio, reqwest ni rusqlite). Aristas añadidas desde el diseño original: `ferimenty-app` depende de `render-plan`, `ferimenty-adapter-ffmpeg` depende de `render-plan` (plan de clips y movimiento animado), `ferimenty-adapter-capture-chromium` implementa también `MotionCapturer`, y los crates `cloud-*` y `licensing` forman un árbol aparte que el binario local no conoce. Excepción (v2): `ferimenty-testkit` puede ser **dev-dependency** de adaptadores, `scene`, `render-plan`, `playbook` y `app` (suites de conformidad); nunca dependencia normal.

---

## 2. Qué se porta de cada módulo Python y a qué crate (b)

Rutas relativas a `_referencia/storyforge/`. "Mejora" = cambio ya decidido en 01/04.

| Archivo Python | Destino Rust | Notas y mejoras |
|---|---|---|
| `src/storyforge/dominio/entidades.py` (`Proyecto`, `Guion`, `VersionGuion`, `FeedbackCritico`, `PersonajeVisual`, `NodoDeAccion`, `Timeline`, `EstiloProyecto`) | `domain::model::*` (3.1) | `NodoDeAccion` -> `Beat`; `prompt_imagen` + `ruta_imagen` -> `Beat.scene: SceneState`; `PersonajeVisual.descripcion_visual` -> `Character` con `symbol_id` del catálogo SVG (consistencia por símbolo fijo, no por texto) |
| `dominio/estados.py` (`EstadoPipeline`, `validar_transicion`) | `domain::logic::state` | Mismos 8 nombres; añade retroceso `reopen_from`, `ENSAMBLADO->ENSAMBLADO`, `GUION_GENERADO->GUION_GENERADO` |
| `dominio/excepciones.py` | `domain::error::FerimentyError` | `RecursoGPUOcupadoError` -> `ResourceBusy`; `OperacionCancelada` -> `Cancelled` (no es fallo) |
| `dominio/presets_tono_guion.py` (tonos y `CATALOGO_RESTRICCIONES_GUION`) | `domain::logic::catalog` (datos estáticos) | Textos tal cual (ES). Servidos por `GET /api/tonos-guion` y `/api/restricciones-guion` |
| `dominio/presets_estilo.py` (stickman, realista, anime...) | `playbook/assets/styles/*.json` | Los estilos admiten [fondos por difusión opcionales](contratos/ESCENAS-FIDELIDAD.md#difusión-local-opcional). `stickman` -> preset `simple-eficaz` (doc 02 §2.1); además `hud-dark`, `flat-night`, `comic-warm`. Los presets fotorrealistas se descartan |
| `puertos/*.py` (9 puertos) | `ports` (3.4) | `Protocol` -> traits `async`; ciclo de vida (`descargar_modelo`, `liberar_vram`) pasa a ser método explícito `unload()` |
| `orquestador.py::generar_guion` | `app::pipeline::script` + `app::roles::{ScriptWriterRole,CriticRole}` | Mantiene: score determinista `score >= umbral` (se descarta el `aprobado` del LLM), mejor versión por score al agotar, evalúa lo ya escrito al cancelar, siempre termina en `GUION_GENERADO`. Mejora: reintento con el error como feedback (máx. 3) |
| `orquestador.py::aprobar_guion` | `app::pipeline::approve_script` | Checkpoint humano: solo lo dispara la entrada (HTTP/MCP/CLI), nunca el ejecutor de etapas |
| `orquestador.py::segmentar` | `app::pipeline::segment` + `SegmenterRole` | LLM propone beats + personajes; código valida (cantidad EXACTA según el modo de densidad de v15: `cantidad` y `ritmo` con tolerancia 0, `automatico` dentro de un rango; proyectos v4 a v14 conservan «hasta `nodos_objetivo` con dos de tolerancia»; cobertura del texto (v6)). Cantidad incorrecta: un reintento con retroalimentación puntual y después ajuste determinista (aviso `segment_count_adjusted`, ver [CAMBIO-15](contratos/CAMBIO-15.md)) y usa `RuleSegmenter` (por oraciones) como respaldo |
| `orquestador.py::generar_audio` (+ `_generar_silencio_wav`) | `app::pipeline::voice` + `SpeechSynthesizer` + `SubtitleAligner` + `VideoAssembler::silence` | Por beat; silencio de 1.5 s si no hay texto; aviso si `|real-objetivo|/objetivo > 15 %` como evento `warning`; cancelación **entre beats** guardando lo hecho |
| `orquestador.py::generar_imagenes` | `app::pipeline::scenes` + `SceneAuthorRole` + `scene::*` + `SceneCapturer` | **Reescrito**: spec -> valida -> sanea -> compila -> captura -> métricas; bucle de autocorrección (doc 02 §6.5); respaldo por plantilla semilla |
| `orquestador.py::ensamblar` / `_agrupar_nodos_en_partes` | `app::pipeline::assemble` + `render-plan::parts` + `adapter-ffmpeg` | Versionado `video_vN.mp4` autoincremental; partes por duración acumulada |
| `orquestador.py::regenerar_imagen_nodo` / `regenerar_audio_nodo` | `app::scene_edit::regenerate_scene` / `regenerate_voice` | Imagen: nueva spec por LLM (o plantilla); audio: TTS + alineación del nodo |
| `orquestador.py::correr_automatico` / `ejecutar_hasta_ensamblado` | `app::pipeline::run_all` | Auto-aprueba solo si score >= umbral; si no, se detiene en `GUION_GENERADO`. `ejecutar_hasta_ensamblado` -> `ferimenty run --force-approve` (CLI/pruebas) |
| `orquestador.py::_emitir` + registro de progreso en `api.py` | `domain::events::ProgressEvent` + `app::events::EventBus` + `EventStore` | De polling en memoria a eventos persistidos con `seq` (SSE + polling de respaldo) |
| `adaptadores/salida/ollama_adapter.py` (prompts `PROMPT_SISTEMA_*`) | `playbook/assets/prompts/*.md` (G) + `app::roles` | Los tres prompts se portan literal como base y se añaden los de escena |
| `ollama_adapter.py` (`_chat`, stream, `_extraer_json`, `_limpiar_texto_guion`) | `adapter-llm-ollama` (transporte/stream/cancelación/`keep_alive:0`) y `domain::logic::llm_text` (quitar `<think>`, fences ```json, cortar en `---`, quitar `[sonido: ...]`, extraer JSON con diagnóstico de truncado) | La limpieza es pura y se prueba con corpus |
| `adaptadores/salida/chatterbox_adapter.py`, `kokoro_adapter.py` | `adapter-tts-say` (real inicial) y `adapter-tts-http` (sidecar con Chatterbox/Kokoro/Pocket) | Se conserva la regla de recorte de referencia a 20 s y `cfg_weight` 0.3 **solo** en el sidecar |
| `stable_ts_adapter.py`, `whisperx_adapter.py` | `adapter-align-proportional` (núcleo); `align-ctc`/`whisper-rs` diferidos | La alineación pasa a ser **palabras con tiempos locales al beat**, igual que el original |
| `comfyui_adapter.py`, `workflows/*.json` | **No se porta** (sustituido por `scene` + `adapter-capture-chromium`) | Se conserva la idea de `seed`: semilla determinista por escena en el compilador |
| `ffmpeg_adapter.py` | `render-plan` (planificador puro) + `adapter-ffmpeg` (ejecutor) | Mejoras: 1080x1920/1920x1080 (no 1024x1024), subtítulos `.ass` por **grupos de 2-4 palabras** (no una por palabra), reutilización de clips por hash, una sola pasada final H.264 |
| `filesystem_repository.py` | `adapter-sqlite` (metadatos/documentos JSON) + `adapter-fs` (binarios) | Layout `proyectos/<id>/{guion,audio,escenas,png,renders,export}`; herramienta `export_project` reproduce los espejos `guion/vN.json` |
| `gestor_gpu.py`, `gestor_gpu_adapter.py` | `ports::ResourceGate` + `app::gate::SemaphoreGate` | "Un modelo pesado a la vez" con `try_acquire` y descarga en `finally`; **crítico en 8 GB** |
| `config.py` | `ferimenty-config` | `STORYFORGE_*` -> `FERIMENTY_*` |
| `adaptadores/entrada/api.py` | `adapter-http` (3.8) | Mismas rutas en español del original + SSE + escenas; `409` por etapa corriendo |
| `scripts/probar_pipeline_real.py`, `monitorear_pipeline.py`, `verificar_entorno.py`, `probar_tts.py`, `probar_alineacion.py`, `probar_generacion_imagen.py` | Subcomandos del bin: `ferimenty run`, `watch`, `doctor`, `probe tts`, `probe align`, `probe scene` | Un solo binario, mismos fines de diagnóstico |
| `frontend/index.html`, `proyecto.html`, `js/app.js`, `js/proyecto.js`, `css/estilos.css` | `front/` (sección 7) | Mismas pantallas; Bootstrap sustituido por tokens Zeedatik; polling -> SSE con respaldo |

Bugs del original que NO se heredan (01 §3.4): `incluir_subtitulos`/`partes_video` no se enviaban al crear; endpoints de edición sin validar estado; porcentaje con sub-paso de otra etapa; ids no renumerados; reutilización de clips no implementada.

---

## 3. Contratos que se CONGELAN en N0 (c)

Viven en código (`domain`, `ports`, `playbook/assets/schemas`) y aquí como especificación normativa. Convenciones: `serde` con `rename_all = "snake_case"` salvo estados (`SCREAMING_SNAKE`); tiempos `chrono::DateTime<Utc>` en RFC 3339; duraciones en `f32` segundos; rutas siempre **relativas** a la carpeta del proyecto; JSON de la API en **inglés para campos nuevos y español para los heredados** **decisión: la API usa los nombres heredados del original (español) en rutas y en los campos del proyecto, e inglés en lo nuevo (`scene`, `spec`, `events`)**, igual que 07 §7.

### 3.1 Tipos de dominio (`ferimenty-domain::model`)

```rust
// ---- ids (String opacos, serializan como string) ----
pub struct ProjectId(pub String);   // UUID v4
pub struct BeatId(pub String);      // "b01".."bNN"; nuevos manuales usan el siguiente número libre; NUNCA se reutiliza ni renumera
pub struct JobId(pub String);       // UUID v4
impl BeatId { pub fn scene_id(&self) -> String /* "b07" -> "s07" */; }

// ---- estado del pipeline: nombres EXACTOS del original ----
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PipelineState {
    Borrador, GuionGenerado, GuionAprobado, Segmentado, AudioListo, ImagenesListas, Ensamblado, Editado,
}
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Stage { Script, Segment, Voice, Scenes, Assemble }

// ---- proyecto ----
pub struct Project {
    pub id: ProjectId,
    pub nombre: String,
    pub prompt_inicial: String,
    pub duracion_objetivo_seg: f32,          // 5..=600 (ver «Videos breves» en CAMBIO-15)
    pub estado: PipelineState,
    pub version: u64,                         // concurrencia optimista; +1 por escritura
    pub ajustes: ProjectSettings,
    pub guion: Script,
    pub personajes: Vec<Character>,
    pub beats: Vec<Beat>,                     // ORDEN = orden de la línea de tiempo
    pub siguiente_beat: u32,                  // contador para ids nuevos
    pub creado_en: DateTime<Utc>,
    pub actualizado_en: DateTime<Utc>,
}
pub struct ProjectSettings {
    pub estilo: StyleConfig,                  // preset + acento + aspecto
    pub nodos_objetivo: u32,                  // def. 20 (3..=60); exacto con densidad `cantidad` (v15)
    pub densidad: Option<SceneDensity>,       // v15: cantidad | ritmo{segundos} | automatico; None = proyecto v4-v14 (máximo con tolerancia 2)
    pub umbral_aprobacion_guion: f32,         // def. 8.0 (0..=10)
    pub max_iteraciones_guion: u32,           // def. 5 (1..=15)
    pub tonos_guion: Vec<String>,             // slugs del catálogo
    pub restricciones_guion_catalogo: Vec<String>,
    pub restricciones_guion: String,          // texto libre
    pub incluir_subtitulos: bool,             // def. true
    pub partes_video: u32,                    // def. 1
    pub voz: VoiceRef,                        // def. Builtin("default")
    pub idioma: String,                       // "es"
    pub modo_imagen: ImageMode,               // Spec (def.) | SpecConFragmentoSvg | HtmlExperimental
}
pub struct StyleConfig { pub preset: String /* "simple-eficaz" */, pub aspecto: Aspect /* 9:16 | 16:9 | 1:1 | 4:5 */, pub acento: Option<String> /* token del preset */, pub resolucion: Option<FrameSize> }
pub struct FrameSize { pub ancho: u32, pub alto: u32 }
pub enum VoiceRef { Builtin(String) /* nombre de voz del adaptador, p.ej. "Monica" */, Sample(String) /* ruta relativa; diferido */ }

// ---- guion ----
pub struct Script { pub versiones: Vec<ScriptVersion>, pub aprobado_por_usuario: bool, pub version_aprobada: Option<u32> }
pub struct ScriptVersion { pub version: u32, pub texto: String, pub feedback: Option<CriticFeedback>, pub creado_en: DateTime<Utc> }
pub struct CriticFeedback { pub score: f32 /*0..10*/, pub comentarios: String, pub aprobado: bool /* recalculado: score >= umbral */ }

// ---- momentos clave ----
pub struct Character { pub nombre: String /* slug */, pub descripcion: String, pub symbol_id: String /* id del catálogo de símbolos SVG */ }
pub struct Beat {
    pub id: BeatId,
    pub texto_narracion: String,              // sin "[sonido: ...]"
    pub concepto: String,                     // <= 8 palabras
    pub tipo: BeatType,                       // title|solo|duo|prop|compare|thought|alert|stat|quote|list|cta
    pub emocion: Emotion,                     // neutral|tension|humor|revelation|calm
    pub fase: Phase,                          // gancho|concepto|mecanismo|ejemplo|peligro|cierre
    pub personajes_presentes: Vec<String>,
    pub duracion_estimada_seg: f32,           // palabras / 2.7
    pub audio: Option<AudioArtifact>,
    pub escena: Option<SceneState>,
}
pub struct AudioArtifact { pub ruta: String, pub duracion_real_seg: f32, pub sha256: String, pub input_hash: String, pub palabras: Vec<AlignedWord> }
pub struct AlignedWord { pub texto: String, pub inicio_seg: f32, pub fin_seg: f32 }   // tiempos LOCALES al audio del beat
pub struct SceneState {
    pub spec: SceneSpec, pub spec_hash: String,
    pub origen: SceneOrigin,                  // llm | plantilla | manual | cliente_mcp
    pub intentos: u32,
    pub estado: SceneStatus,                  // pendiente | valida | capturada | con_advertencias | fallida | respaldo
    pub informe: Option<ValidationReport>,
    pub png: Option<PngArtifact>,
}
pub struct PngArtifact { pub ruta: String, pub ancho: u32, pub alto: u32, pub sha256: String, pub input_hash: String }

// ---- hashes de obsolescencia (dominio puro, sha256 de JSON canónico con claves ordenadas) ----
// audio.input_hash = H(texto_narracion, voz, idioma, version_adaptador_tts)
// png.input_hash   = H(spec_hash, preset, aspecto, version_compilador)
// Un artefacto es OBSOLETO si su input_hash != el recalculado. Nunca se borra al detectarlo.
pub fn audio_input_hash(b: &Beat, s: &ProjectSettings, tts_version: &str) -> String;
pub fn scene_input_hash(spec_hash: &str, s: &ProjectSettings, compiler_version: &str) -> String;
```

### 3.2 Máquina de estados (`domain::logic::state`)

| Desde | Hacia permitido | Quién |
|---|---|---|
| `BORRADOR` | `GUION_GENERADO` | etapa `script` |
| `GUION_GENERADO` | `GUION_GENERADO`, `GUION_APROBADO` | `script` / **humano** (`approve_script`) |
| `GUION_APROBADO` | `SEGMENTADO`, `GUION_GENERADO` (reabrir) | `segment` / `reopen_from(Script)` |
| `SEGMENTADO` | `AUDIO_LISTO`, `GUION_APROBADO` (reabrir segmentación) | `voice` / `reopen_from(Segment)` |
| `AUDIO_LISTO` | `IMAGENES_LISTAS`, `SEGMENTADO` | `scenes` / `reopen_from(Voice)` |
| `IMAGENES_LISTAS` | `ENSAMBLADO`, `AUDIO_LISTO` | `assemble` / `reopen_from(Scenes)` |
| `ENSAMBLADO` | `EDITADO`, `ENSAMBLADO` | edición + `assemble` |
| `EDITADO` | `EDITADO`, `ENSAMBLADO` | `assemble` |

```rust
pub fn validate_transition(from: PipelineState, to: PipelineState) -> Result<(), FerimentyError>; // InvalidTransition
pub fn required_state_for(stage: Stage) -> &'static [PipelineState];   // p.ej. Voice => [Segmentado]; Assemble => [ImagenesListas, Ensamblado, Editado]
pub fn reopen_from(p: &mut Project, stage: Stage) -> Vec<StaleMark>;    // marca obsoleto (no borra) y mueve el estado hacia atrás
```
Regla de edición: editar `texto_narracion` marca el audio y la escena del beat obsoletos; editar la spec marca solo el PNG; ninguna edición cambia `estado` salvo el re-ensamblado (`ENSAMBLADO/EDITADO -> EDITADO` cuando hubo ediciones desde el último MP4, si no `ENSAMBLADO`).

### 3.3 Errores (`domain::error`)

```rust
#[derive(thiserror::Error, Debug, Clone, Serialize, Deserialize)]
pub enum FerimentyError {
    #[error("proyecto no encontrado: {0}")]            NotFound(String),
    #[error("transición no permitida: {from:?} -> {to:?}")] InvalidTransition { from: PipelineState, to: PipelineState },
    #[error("etapa en curso en el proyecto {0}")]      StageRunning(String),             // HTTP 409
    #[error("versión desactualizada: esperada {expected}, actual {actual}")] Conflict { expected: u64, actual: u64 }, // 409
    #[error("validación: {0}")]                         Validation(ValidationReport),    // 400/422; MCP: isError con cuerpo
    #[error("recurso pesado ocupado: {0}")]             ResourceBusy(String),            // 409
    #[error("operación cancelada")]                     Cancelled,                       // no es fallo
    #[error("dependencia externa: {service}: {message}")] External { service: String, message: String, retryable: bool },
    #[error("salida del LLM inválida: {0}")]            LlmOutput(String),               // reintentable con feedback
    #[error("herramienta ausente: {0}")]                ToolMissing(String),             // ffmpeg, chromium...
    #[error("ruta no permitida: {0}")]                  PathDenied(String),
    #[error("interno: {0}")]                            Internal(String),
}
impl FerimentyError { pub fn code(&self) -> &'static str; /* NOT_FOUND, INVALID_TRANSITION, STAGE_RUNNING, CONFLICT, SCHEMA_INVALID, RESOURCE_BUSY, CANCELLED, EXTERNAL, LLM_OUTPUT, TOOL_MISSING, PATH_DENIED, INTERNAL */ }

pub struct ValidationReport { pub ok: bool, pub errors: Vec<ValidationIssue>, pub warnings: Vec<ValidationIssue>, pub metrics: serde_json::Value, pub auto_fixes: Vec<String> }
pub struct ValidationIssue {
    pub code: String,          // schema | text_overflow | out_of_safe_zone | fragment_rejected | low_contrast | unreadable_at_576 | too_many_cast | font_missing | blank_image | clipped_edges ...
    pub path: String,          // JSON pointer dentro de la spec, p.ej. "/title/text"
    pub message: String,
    pub hint: Option<String>,  // regla de una línea para el LLM ("title.text a <= 5 palabras")
    pub fix: Option<serde_json::Value>,   // parche JSON sugerido (RFC 6902 simplificado: {path, value})
}
```

### 3.4 Esquema JSON de escena (doc 02 §6.2) y reglas

Archivo normativo: `crates/ferimenty-playbook/assets/schemas/scene.schema.json` (JSON Schema 2020-12, `additionalProperties:false`). El tipo Rust `SceneSpec` (en `domain::model::scene`) lo refleja 1:1 y un test de `scene` comprueba que ambos coinciden. Recorte del núcleo respecto al doc 02: sin `sfx`, sin `layers` de dos capas (siempre `["art","text"]` en una sola imagen), y se añade `fragment` (nivel 2) y `seed`.

```json
{
  "schema_version": 1,
  "scene_id": "s07",
  "beat_id": "b07",
  "est_duration": 3.9,
  "duration": null,
  "aspect": "9:16",
  "template": "duo-dialogue",
  "style_ref": "simple-eficaz",
  "phase": "mecanismo",
  "bg": {"token": "granate", "vignette": 1},
  "title": {"text": "LA PRIMERA VEZ QUE ENTRA EN CONTACTO", "accent_word": null},
  "chip": null,
  "cast": [
    {"id": "cuerpo",  "pose": "front", "expression": "worried",    "slot": "left",  "scale": 1.0},
    {"id": "defensa", "pose": "peek",  "expression": "suspicious", "slot": "right", "scale": 0.6}
  ],
  "props": [{"id": "flor", "slot": "above-left"}],
  "marks": ["sweat"],
  "hero": "cast.0",
  "framing": {"focus": {"x": 0.5, "y": 0.55}, "safe_profile": "tiktok-9x16"},
  "camera": {"move": "push-in", "amount": 1, "anchor": "focus"},
  "transition_in": {"kind": "cut"},
  "fragment": null,
  "seed": 7
}
```
Con fragmento de nivel 2 (un solo hueco por escena):
```json
"fragment": {"slot": "prop-1", "viewbox": "0 0 200 200",
             "svg": "<g><use href=\"#bell\" x=\"40\" y=\"20\"/><circle cx=\"100\" cy=\"140\" r=\"18\" fill=\"var(--tok-acento)\" stroke=\"var(--ink)\"/></g>"}
```
Reglas congeladas (de doc 02 §3, §6.3, §6.6): enums cerrados para `template`, `phase`, `camera.move`, `transition_in.kind`; `cast` <= 2, `props` <= 3, `marks` <= 4; `title.text` <= 64 caracteres y <= 7 palabras; `chip` <= 28; `est_duration` en [1.5, 8]; fragmento: lista blanca de etiquetas (`svg g path circle ellipse rect line polyline polygon use defs linearGradient radialGradient stop`), sin `script`, `foreignObject`, `image`, `href` externo, `style` con `url()`, filtros ni `animate`; colores solo `var(--tok-*)`; <= 40 nodos; <= 16 KB. Plantillas del núcleo (v1): las 9 de `simple-eficaz` (`title-infographic`, `solo-reaction`, `duo-dialogue`, `prop-focus`, `scale-compare`, `thought-memory`, `alert-scene`, `quote-card`, `cta-end`) + `scene-vector` (lienzo libre con un fragmento SVG). Las de `hud-dark`, `flat-night` y `comic-warm` se agregan sin tocar el contrato (solo amplían el enum + `playbook`).

Modo `HtmlExperimental`: el LLM entrega `html` (<= 80 líneas) en vez de `template`; pasa por el sanitizador de HTML (lista blanca de etiquetas, sin `script`, sin red, sin `@import`, `url()` solo a `assets/` local) y se renderiza con JavaScript **desactivado** en Chromium. No es el camino por defecto.

Contratos de `scene` (funciones puras, firmas congeladas):
```rust
pub fn validate_spec(spec: &serde_json::Value, style: &StyleConfig) -> ValidationReport;           // esquema + límites
pub fn sanitize_svg(svg: &str) -> Result<String, Vec<ValidationIssue>>;                             // lista blanca, normaliza
pub fn autofix(spec: SceneSpec, report: &ValidationReport) -> (SceneSpec, Vec<String>);            // correcciones SIN LLM (recortar, bajar scale/amount, contraste)
pub fn compile_to_html(spec: &SceneSpec, style: &StyleTokens, assets: &AssetCatalog) -> CompiledScene; // {html, root_id, expected_size:(w,h), metrics_script_present: true}
pub fn fallback_spec(beat: &Beat, style: &StyleConfig) -> SceneSpec;                                // plantilla semilla con textos truncados
pub fn spec_hash(spec: &SceneSpec) -> String;
pub const COMPILER_VERSION: &str;
```

### 3.5 Puertos salientes (`ferimenty-ports::out`)

Todos `#[async_trait] pub trait X: Send + Sync`; se usan como `Arc<dyn X>`.

```rust
pub struct CancelToken(Arc<AtomicBool>);      // en domain; is_cancelled(), cancel(); clonable
pub trait Clock: Send + Sync { fn now(&self) -> DateTime<Utc>; }
pub trait IdGen: Send + Sync { fn new_id(&self) -> String; }

// ---------- LLM ----------
pub enum LlmRole { ScriptWriter, Critic, Segmenter, SceneAuthor, SceneFixer }
pub enum Thinking { Off, Budget { max_tokens: u32 } }
pub struct ChatRequest {
    pub role: LlmRole,                        // permite al FakeLlm responder por rol
    pub system: String, pub user: String,
    pub json_schema: Option<serde_json::Value>,  // salida estructurada (Ollama `format`)
    pub temperature: f32, pub max_tokens: u32,
    pub thinking: Thinking,
    pub stream_to: Option<Arc<dyn TokenSink>>,   // para progreso en vivo (tok/s)
}
pub struct ChatResponse { pub content: String, pub thinking: Option<String>, pub tokens_in: u32, pub tokens_out: u32, pub truncated: bool,
    pub thinking_truncated: bool, pub thinking_tokens: Option<u32> /* v2, serde default */ }
#[async_trait] pub trait LlmBackend {
    async fn chat(&self, req: ChatRequest, cancel: &CancelToken) -> Result<ChatResponse, FerimentyError>;
    async fn unload(&self) -> Result<(), FerimentyError>;       // Ollama: keep_alive 0
    fn describe(&self) -> BackendInfo;                           // {adapter, model, license}
}

// ---------- Voz y tiempos ----------
pub struct SpeechRequest { pub text: String, pub voice: VoiceRef, pub language: String, pub out_wav: PathBuf /* ya resuelta por app */ }
pub struct SpeechResult { pub duration_s: f32, pub sample_rate: u32 }
#[async_trait] pub trait SpeechSynthesizer {
    async fn synthesize(&self, req: SpeechRequest, cancel: &CancelToken) -> Result<SpeechResult, FerimentyError>; // texto vacío -> silencio 1.5 s
    async fn list_voices(&self) -> Result<Vec<VoiceInfo>, FerimentyError>;
    fn version(&self) -> String;                                  // entra en audio_input_hash
}
#[async_trait] pub trait SubtitleAligner {
    async fn align(&self, wav: &Path, text: &str, language: &str, duration_s: f32) -> Result<Vec<AlignedWord>, FerimentyError>;
}

// ---------- Escenas y video ----------
pub struct CaptureRequest { pub html: String, pub assets_dir: PathBuf, pub width: u32, pub height: u32, pub scale: u32 /*1|2*/, pub out_png: PathBuf, pub level: CaptureLevel /* Dom | DomAndPixels */ }
pub struct CaptureResult { pub dom_metrics: serde_json::Value, pub pixel_metrics: serde_json::Value, pub issues: Vec<ValidationIssue>, pub sha256: String, pub width: u32, pub height: u32 }
#[async_trait] pub trait SceneCapturer { async fn capture(&self, req: CaptureRequest, cancel: &CancelToken) -> Result<CaptureResult, FerimentyError>; fn version(&self) -> String; }

pub struct AssembleRequest { pub plan: RenderPlan /* de render-plan; rutas absolutas ya resueltas */, pub out_mp4: PathBuf }
pub struct AssembleResult { pub duration_s: f32, pub parts: Vec<PathBuf>, pub report: serde_json::Value /* audio_present, words_in_subtitles_pct, black_frames */ }
#[async_trait] pub trait VideoAssembler {
    async fn assemble(&self, req: AssembleRequest, progress: &dyn ProgressSink, cancel: &CancelToken) -> Result<AssembleResult, FerimentyError>;
    async fn silence(&self, out_wav: &Path, seconds: f32) -> Result<(), FerimentyError>;
    async fn probe(&self, media: &Path) -> Result<MediaInfo, FerimentyError>;       // ffprobe
}

// ---------- Persistencia ----------
#[async_trait] pub trait ProjectRepository {
    async fn create(&self, p: &Project) -> Result<(), FerimentyError>;
    async fn get(&self, id: &ProjectId) -> Result<Project, FerimentyError>;
    async fn list(&self) -> Result<Vec<ProjectSummary>, FerimentyError>;           // orden actualizado_en desc
    async fn save(&self, p: &Project, expected_version: u64) -> Result<u64, FerimentyError>; // Conflict si no coincide; devuelve la nueva
    async fn delete(&self, id: &ProjectId) -> Result<(), FerimentyError>;
}
#[async_trait] pub trait ArtifactStore {
    async fn resolve(&self, id: &ProjectId, rel: &str) -> Result<PathBuf, FerimentyError>;   // rechaza ".." y absolutas (PathDenied); crea carpetas
    async fn put_bytes(&self, id: &ProjectId, rel: &str, bytes: &[u8]) -> Result<String /*sha256*/, FerimentyError>; // atómico (tmp + rename)
    async fn exists(&self, id: &ProjectId, rel: &str) -> bool;
    async fn remove_project(&self, id: &ProjectId) -> Result<(), FerimentyError>;
    async fn list_renders(&self, id: &ProjectId) -> Result<Vec<RenderFile>, FerimentyError>;  // mtime desc
}
#[async_trait] pub trait JobRepository { async fn upsert(&self, j: &Job) -> Result<(), FerimentyError>; async fn get(&self, id: &JobId) -> Result<Job, FerimentyError>; async fn list_by_project(&self, id: &ProjectId, limit: u32) -> Result<Vec<Job>, FerimentyError>; async fn mark_interrupted_on_boot(&self) -> Result<u32, FerimentyError>; }
#[async_trait] pub trait EventStore { async fn append(&self, e: NewEvent) -> Result<u64 /*seq*/, FerimentyError>; async fn since(&self, id: &ProjectId, after_seq: u64, limit: u32) -> Result<Vec<ProgressEvent>, FerimentyError>; async fn last_seq(&self, id: &ProjectId) -> u64; }

// ---------- Recursos ----------
#[async_trait] pub trait ResourceGate { async fn try_acquire(&self, tag: &str) -> Result<GateGuard, FerimentyError>; /* ResourceBusy; el guard descarga al caer vía unload() */ }
pub trait ProgressSink: Send + Sync { fn emit(&self, step: u32, total: u32, message: &str); }
pub trait TokenSink: Send + Sync { fn on_tokens(&self, delta: &str, total_out: u32); }
```

### 3.6 Puertos entrantes / casos de uso (`ferimenty-ports::inbound`)

Los usan `adapter-http`, `adapter-mcp` y la CLI. Todos devuelven `Result<_, FerimentyError>`. Las etapas largas **no bloquean**: devuelven `JobId` y el progreso va por eventos.

```rust
#[async_trait] pub trait ProjectService {
    async fn create(&self, req: CreateProject) -> Result<ProjectSummary, FerimentyError>;
    async fn list(&self) -> Result<Vec<ProjectSummary>, FerimentyError>;
    async fn get(&self, id: &ProjectId) -> Result<Project, FerimentyError>;
    async fn update(&self, id: &ProjectId, patch: ProjectPatch, expected_version: Option<u64>) -> Result<Project, FerimentyError>;
    async fn delete(&self, id: &ProjectId) -> Result<(), FerimentyError>;       // StageRunning si hay etapa activa
    async fn status(&self, id: &ProjectId) -> Result<PipelineStatus, FerimentyError>; // estado, etapas, obsolescencia, next_steps, job activo
}
#[async_trait] pub trait PipelineService {
    // Ferimenty genera con SU LLM / TTS / Chromium / ffmpeg
    async fn run_stage(&self, id: &ProjectId, stage: Stage) -> Result<JobId, FerimentyError>;     // 409 StageRunning
    async fn run_all(&self, id: &ProjectId, force_approve: bool) -> Result<JobId, FerimentyError>;
    async fn cancel(&self, id: &ProjectId) -> Result<(), FerimentyError>;
    async fn approve_script(&self, id: &ProjectId, version: u32) -> Result<PipelineState, FerimentyError>; // síncrono
    async fn reopen_from(&self, id: &ProjectId, stage: Stage) -> Result<Vec<StaleMark>, FerimentyError>;
    // El LLM del CLIENTE entrega contenido (modo MCP); mismo validador
    async fn submit_script(&self, id: &ProjectId, paragraphs: Vec<ScriptParagraph>, expected_version: Option<u64>) -> Result<ScriptSubmitReport, FerimentyError>;
    async fn submit_beats(&self, id: &ProjectId, beats: Vec<BeatInput>, expected_version: Option<u64>) -> Result<ValidationReport, FerimentyError>;
    async fn get_job(&self, job: &JobId) -> Result<Job, FerimentyError>;
}
#[async_trait] pub trait SceneEditService {
    async fn list_scenes(&self, id: &ProjectId) -> Result<Vec<SceneSummary>, FerimentyError>;
    async fn get_scene(&self, id: &ProjectId, beat: &BeatId) -> Result<Beat, FerimentyError>;
    async fn submit_scene_spec(&self, id: &ProjectId, beat: &BeatId, spec: serde_json::Value, expected_version: Option<u64>) -> Result<SceneSubmitReport, FerimentyError>; // valida+autofix+(captura si level=full)
    async fn validate_scene(&self, id: &ProjectId, beat: &BeatId, level: ValidateLevel) -> Result<ValidationReport, FerimentyError>;
    async fn capture_scene(&self, id: &ProjectId, beat: &BeatId, scale: u32) -> Result<PngArtifact, FerimentyError>;
    async fn regenerate_scene(&self, id: &ProjectId, beat: &BeatId, mode: RegenMode /* Llm | Template | ApplySpec(spec) */) -> Result<JobId, FerimentyError>;
    async fn regenerate_voice(&self, id: &ProjectId, beat: &BeatId) -> Result<JobId, FerimentyError>;
    async fn edit_beat(&self, id: &ProjectId, beat: &BeatId, patch: BeatPatch) -> Result<Beat, FerimentyError>;   // texto_narracion, concepto, ...
    async fn add_beat(&self, id: &ProjectId, after: Option<BeatId>, input: BeatInput) -> Result<BeatId, FerimentyError>;
    async fn delete_beat(&self, id: &ProjectId, beat: &BeatId) -> Result<(), FerimentyError>;
    async fn reorder_beats(&self, id: &ProjectId, order: Vec<BeatId>) -> Result<(), FerimentyError>;      // permutación exacta
}
#[async_trait] pub trait CatalogService { async fn styles(&self) -> Vec<StylePresetInfo>; async fn tones(&self) -> BTreeMap<String,String>; async fn restrictions(&self) -> BTreeMap<String,String>; async fn templates(&self, preset: Option<&str>) -> Vec<TemplateInfo>; async fn voices(&self) -> Result<Vec<VoiceInfo>, FerimentyError>; async fn health(&self) -> HealthReport; }
#[async_trait] pub trait EventQuery { async fn since(&self, id: &ProjectId, after_seq: u64) -> Result<Vec<ProgressEvent>, FerimentyError>; fn subscribe(&self, id: &ProjectId) -> BoxStream<'static, ProgressEvent>; }
```

### 3.7 Eventos de progreso (`domain::events`)

Persistidos por `EventStore` con `seq` por proyecto (monótono). Mismo contenido por SSE y por polling.

```rust
pub struct ProgressEvent { pub seq: u64, pub project_id: ProjectId, pub ts: DateTime<Utc>, pub job_id: Option<JobId>, #[serde(flatten)] pub kind: EventKind }
#[serde(tag = "type", rename_all = "snake_case")]
pub enum EventKind {
    StageQueued   { stage: Stage },
    StageStarted  { stage: Stage },
    Progress      { stage: Stage, step: u32, total: u32, percent: f32, message: String, beat_id: Option<BeatId>, tok_s: Option<f32> },
    Warning       { stage: Stage, code: String, message: String },
    SceneReady    { beat_id: BeatId, spec_hash: String, origin: SceneOrigin, attempts: u32 },
    SceneFallback { beat_id: BeatId, reason: String },
    SceneStale    { beat_id: BeatId },
    ScriptVersion { version: u32, score: Option<f32> },
    StageCompleted{ stage: Stage },
    StageFailed   { stage: Stage, code: String, message: String },
    StageCanceled { stage: Stage },
    StateChanged  { from: PipelineState, to: PipelineState },
}
```
JSON de ejemplo (línea SSE `id: 42` / `event: progress` / `data:`):
```json
{"seq":42,"project_id":"3f2c...","ts":"2026-11-17T20:15:03Z","job_id":"a9d1...","type":"progress","stage":"scenes","step":7,"total":20,"percent":30.0,"message":"escena b07: capturando PNG","beat_id":"b07","tok_s":null}
```
`percent = 100*(step-1)/total` **calculado por la etapa activa** (corrige el original, que arrastraba pasos de etapas previas).

### 3.8 API HTTP (`adapter-http`)

Base `http://127.0.0.1:8787` (solo loopback por defecto). Errores: `application/problem+json` `{ "code": "STAGE_RUNNING", "message": "...", "details": {...} }` con el estado HTTP de la sección 3.3. Sin prefijo `/api/v1` en el núcleo (un solo cliente propio; el versionado llega con la capa web). Rutas y campos heredados del original (01 §3.4) en español; lo nuevo en inglés.

| Método y ruta | Cuerpo -> respuesta | Notas |
|---|---|---|
| `GET /api/salud` | `{status:"ok", version, adapters:{llm:"ollama:qwen3:4b-instruct-2507-q4_K_M", tts:"say", align:"proportional", capture:"chromium", assembler:"ffmpeg"}, tools:{ffmpeg:true, chromium:true, ollama:true}}` | `tools` indica qué herramientas usa el perfil activo. La respuesta indica que el servidor está disponible. |
| `GET /api/sistema` | Campos de `/api/salud`, con `llm` opcional | Ollama añade `endpoint`, `connected`, `models` por función y `error`. El sondeo consulta el catálogo instalado sin cargar los modelos. |
| `GET /api/proyectos/{id}/marcas` | `{marcas:[{beat_id,reason,auto}]}` | recalcula las marcas automáticas (placeholder, subject_missing, repeats, low_coverage) y devuelve todas |
| `PUT /api/proyectos/{id}/marcas` | `{marcas:[…]}` | cuerpo `{escenas:[beat_id]}`: reemplaza las marcas manuales (hasta 60) |
| `GET /api/proyectos/{id}/ilustraciones` | `{mode,style,width,height,rules,tasks[]}` | qué debe ilustrar la IA externa según el modo (híbrido: solo lo marcado; optimizado y detallado: todo) |
| `POST /api/proyectos/{id}/estilo/referencias` | `{id,mime,bytes,sha256,name}` (201; 200 si ya estaba) | cuerpo = imagen PNG, JPEG o WebP de hasta 5 MiB, tipo por los primeros bytes; hasta 4; solo con `ajustes.ia.mode` optimizado o detallado |
| `DELETE /api/proyectos/{id}/estilo/referencias/{ref}` | `{ok}` | quita la referencia de los ajustes y borra el archivo |
| `GET /api/equipo` | `{sistema,cpu,nucleos,ram_gib,ram_libre_gib,gpus[{nombre,tipo,memoria_gib}],recomendacion:{modelo,contexto,usa_gpu,aviso}|null}` | `ferimenty-hw`; solo lectura, no carga modelos |
| `GET /api/conexiones/sondeo` | `{servidores:[{nombre,url,modelos[]}]}` | sondea Ollama, LM Studio, llama.cpp o LocalAI, Jan, vLLM y KoboldCpp en 127.0.0.1 |
| `GET /api/arranque` | `{version_documentos,terminos:{aceptados,version,aceptados_en},voz:<GET /voces/modelo>,modelo_local:{estado,modelo,bytes_hechos,bytes_total,ollama,mensaje},espacio_libre_bytes,cuenta:{decidido},completo}` | primer arranque (docs/contratos/PRIMER-ARRANQUE.md); estado en `arranque.json`; `completo = terminos.aceptados && voz.estado == listo && modelo_local.estado in {listo, omitido}`; `espacio_libre_bytes` es `null` si no se pudo medir |
| `POST /api/arranque/terminos` | mismo estado que `GET /api/arranque` | cuerpo `{version}`; `422` si no es la versión vigente de los documentos |
| `POST /api/arranque/modelo-local/instalar` | `202` con el estado | descarga con `POST /api/pull` de Ollama (loopback) el modelo de `GET /api/equipo`; `422` sin documentos aceptados o sin espacio libre (dice cuánto falta); `503` si Ollama no está instalado o abierto |
| `POST /api/arranque/vision-local/instalar`, `POST /api/arranque/vision-local/cancelar`, `POST /api/arranque/vision-local/omitir` | `202` / `200` con el estado | opcional: descarga `qwen3-vl:2b` con Ollama para la revisión visual local; no entra en `completo`; el estado trae `vision_local {estado, modelo, bytes_hechos, bytes_total, mensaje}` |
| `POST /api/arranque/difusion-local/instalar`, `POST /api/arranque/difusion-local/cancelar`, `POST /api/arranque/difusion-local/omitir` | `202` / `200` con el estado | opcional, solo Mac con Apple Silicon: instala Stable Diffusion 1.5 y un entorno de Python aislado (pesos y dependencias con hash); el estado trae `difusion_local {disponible, estado, bytes_hechos, bytes_total, mensaje}`; no entra en `completo` |
| `POST /api/arranque/modelo-local/cancelar`, `POST /api/arranque/modelo-local/omitir` | `200` con el estado | omitir da el modelo local por resuelto; `409` si hay una descarga en curso |
| `POST /api/arranque/conectar-ia` | `{resultados:[{cliente,resultado,mensaje}],reiniciar[]}` | cuerpo `{client: auto|estado|codex|claude-code|claude-desktop|opencode|openclaw}` (`estado` no cambia nada y devuelve `{clientes:[{id,cliente,instalado,estado}]}` con `estado` = `conectado`, `sin_conectar`, `distinto`, `no_instalado` o `error`); misma lógica que `ferimenty connect`; `400` si el cliente no es válido |
| `GET /api/cuenta` | `{estado:sin_decidir\|invitado\|vinculada,decidido,plan:gratis\|premium,correo:null,usuario,cuota:{limite\|null,usados,restan\|null,reinicia_en,aplicada},origen,conexion:ok\|sin_conexion,vinculo:null\|{estado:pendiente\|vinculada\|expirada\|error,codigo,expira_en}}` | cuenta (docs/notas-agente-cuenta.md); `limite:null` = sin tope; `aplicada:false` = sin licencia firmada vigente, la cuota solo se muestra; `correo` siempre `null` (Cloud no lo entrega a la app) |
| `POST /api/cuenta/vincular` | `202 {codigo,url,expira_en,navegador_abierto}` | cuerpo `{}`; código de dispositivo + sondeo en segundo plano; `503` sin conexión o sin llaves de confianza; `422` sin documentos aceptados |
| `GET /api/cuenta/vincular` | `{estado,codigo,expira_en}` | `404` si nunca se inició (y no está vinculada) |
| `POST /api/cuenta/continuar-sin-cuenta`, `POST /api/cuenta/cerrar-sesion` | igual que `GET /api/cuenta` | cuerpo `{}`; sin conexión no es error |
| `POST /api/cuenta/abrir-web` | `{url,navegador_abierto}` | cuerpo `{destino: cuenta\|planes}`; solo abre URLs del origen configurado; `422` si el destino no es válido |
| `GET /api/configuracion/idioma` | `{idioma}` | preferencia de interfaz para la instalación, `es` si no se configuró |
| `PUT /api/configuracion/idioma` | `{idioma}` | cuerpo `{idioma: es\|en}`, se guarda para la próxima apertura y es el valor inicial de los proyectos nuevos |
| `GET /api/configuracion/modelo-local` | `{actual: {adapter,base_url,model}|null, servidores:[{nombre,url,modelos[]}]}` | los modelos que ya hay abiertos en esta máquina (Ollama, LM Studio, llama.cpp…) y el que eligió la persona; solo lectura |
| `PUT /api/configuracion/modelo-local` | `{actual}` | cuerpo `{adapter: ollama|openai, base_url, model}`; se comprueba que el servidor responde y tiene ese modelo; `base_url` https o loopback; se guarda en `modelo-local.json` y se aplica al volver a abrir la app; `422` si no valida |
| `DELETE /api/configuracion/modelo-local` | `{actual: null}` | vuelve al modelo del perfil |
| `GET /api/estilos` | `{estilos:[{id,nombre,descripcion,imagenes:[{id,mime,bytes}]}]}` | biblioteca de estilos de dibujo de la persona (global; la consulta una IA de pago por MCP con `list_my_styles`) |
| `POST /api/estilos` | `201` el estilo | cuerpo `{nombre, descripcion}` (nombre 1 a 60, descripción hasta 800); `422` si no valen o ya hay 12 |
| `PUT /api/estilos/{id}` | el estilo | cuerpo `{nombre, descripcion}`; `404` si no existe |
| `DELETE /api/estilos/{id}` | `{ok:true}` | borra el estilo y sus imágenes |
| `POST /api/estilos/{id}/imagenes` | `201` el estilo | cuerpo = la imagen (PNG, JPEG o WebP por los primeros bytes, hasta 5 MiB); hasta 4 por estilo; la misma imagen dos veces es una sola |
| `DELETE /api/estilos/{id}/imagenes/{imagen}` | el estilo | quita la imagen y borra el archivo |
| `GET /api/proyectos/{id}/control-ia` | `{activa:bool, restan_s:number}` | si una IA de pago está trabajando en el proyecto (cada acción suya por MCP renueva una marca de 15 min en `ia-control.json`); mientras `activa`, `POST /correr-automatico` y `POST /etapas/{etapa}` responden `409` con `code: IA_CONTROLA` |
| `DELETE /api/proyectos/{id}/control-ia` | `{activa:false, restan_s:0}` | la persona retoma el control: borra la marca |
| `GET /api/estilos/{id}/imagenes/{imagen}` | la imagen | para mostrar la miniatura |
| `GET /api/cuenta` | `{estado:sin_decidir\|invitado\|vinculada,decidido,plan:gratis\|premium,correo,cuota:{limite,usados,restan,reinicia_en},origen,conexion:ok\|sin_conexion,vinculo}` | cuenta opcional (docs/18 DD-1, DD-13): `limite` y `restan` son `null` si no hay tope; `reinicia_en` en RFC 3339 UTC; `vinculo` es `null` o `{estado:pendiente\|vinculada\|expirada\|error,codigo,expira_en}`; con `conexion:sin_conexion` la app sigue funcionando y no bloquea nada |
| `POST /api/cuenta/vincular` | `202` `{codigo,url,expira_en,navegador_abierto}` | cuerpo `{}`; el servidor abre en el navegador del sistema la página de acceso del dominio oficial; la interfaz solo muestra el código y nunca pide contraseña |
| `GET /api/cuenta/vincular` | `{estado:pendiente\|vinculada\|expirada\|error,codigo,expira_en}` | la interfaz lo consulta cada ~2 s mientras `pendiente` |
| `POST /api/cuenta/continuar-sin-cuenta`, `POST /api/cuenta/cerrar-sesion` | mismo cuerpo que `GET /api/cuenta` | cuerpo `{}`; continuar deja `decidido=true` con `estado=invitado` (1 video al día); cerrar sesión vuelve a `invitado` |
| `POST /api/cuenta/abrir-web` | `{url,navegador_abierto}` | cuerpo `{destino:cuenta\|planes}`; abre la web oficial en el navegador del sistema; el cobro y el cambio de plan ocurren solo allí (DD-13) |
| `GET /api/presets-estilo` | `{presets:[{id,nombre,aspectos,plantillas[]}]}` | del `playbook` |
| `GET /api/animacion-3d` | `{available,reason,engine,limit,unlimited,used_today,resets_at}` | `reason`: `sin_motor`, `sin_cuota_configurada` o `cupo_agotado` |
| `GET /api/proyectos/{id}/animacion-3d` | lo anterior para ese proyecto, más `{scenes,ready}` | escenas 3D entregadas; `ready` = se puede ensamblar en 3D |
| `GET /api/tonos-guion`, `GET /api/restricciones-guion` | `{tonos:{slug:descripcion}}`, `{restricciones:{...}}` | igual que el original |
| `GET /api/voces` | `{voces:[{id,nombre,idioma,tipo:"builtin"\|"sample",calidad?,genero?,requiere_modelo?}], clonacion:{disponible,estado}, motor:{estado,...}}` | v14: `clonacion.estado` es `disponible`, `modelo_no_descargado` (hay motor, faltan los pesos) o `proximamente` (sin motor). `calidad`: `alta` (Qwen3-TTS) o `baja` (respaldo `say`/eSpeak) |
| `GET /api/voces/atestacion` | `{version,sha256,titulo,declaraciones[],texto,minimo_seg,maximo_seg,recomendado_seg,tamano_maximo_bytes,maximo_voces_propias}` | v14: texto vigente de la atestación, tal cual el de la política de voz §3, y su huella |
| `GET /api/voces/modelo` | `{estado:"no_aplica"\|"no_instalado"\|"instalando"\|"listo"\|"error",motor,modelo,fase,bytes_hechos,bytes_total,archivo,mensaje,clonacion}` | v14: descarga y servicio del modelo de voz |
| `POST /api/voces/modelo/descargar`, `POST /api/voces/modelo/cancelar` | -> `202` con el estado / `{ok:true}` | v14: descarga en segundo plano, con hash y reanudable; cancelar conserva lo descargado |
| `POST /api/voces/propias` | cuerpo binario (audio, hasta 25 MiB) + query `nombre,atestacion_version,atestacion_sha256,declaraciones=1,2,3,4,mayor_de_edad=true,idioma?,texto_muestra?` -> `201` `{id:"clon-<12 hex>",nombre,idioma,tipo:"sample"}` | v14: único endpoint con tope propio (el resto sigue en 128 KiB). `404` sin motor de réplica; `422` con `sample_format`, `sample_too_large`, `sample_too_short`, `sample_too_long`, `sample_silent`, `sample_malformed`, `consent_missing`, `adult_required`, `attestation_outdated`, `voice_limit` o `voice_engine_not_ready` |
| `DELETE /api/voces/{id}` | -> `{ok:true}` | v14: «olvidar esta voz»; solo ids `clon-<12 hex>`; las voces incluidas no se borran (`404`) |
| `GET /api/voces/{id}/preview` | `audio/wav` | muestra con una frase fija en español; se sintetiza una vez y se guarda en `_voces/preview/` del almacén; `404` si la voz no existe |
| `GET /api/biblioteca` | `{simbolos:[{id,label,score}]}` | búsqueda de símbolos de la biblioteca (contrato v13) por palabras clave en español, `?q=` y `?limite=` (1 a 12); léxica y determinista |
| `GET /api/biblioteca/{id}/svg` | `image/svg+xml` | vista previa del símbolo `ic-<nombre>` ya saneado y estilizado, con colores fijos; `404` si no existe |
| `GET /api/proyectos` | `[{id,nombre,estado,actualizado_en}]` | orden `actualizado_en` desc |
| `POST /api/proyectos` | `CrearProyectoRequest` -> `{id, estado}` | campos del original + `estilo_preset` (def. `simple-eficaz`), `aspecto`, `voz`, `incluir_subtitulos` y `partes_video` **sí se envían**. `ajustes.modo_guion` es opcional (`fast\|thinking`, por defecto `fast`). |
| `GET/PATCH/DELETE /api/proyectos/{id}` | `Project` completo / parche / `{ok:true}` | `PATCH` acepta `If-Match: <version>`; `409` si hay etapa |
| `GET /api/proyectos/{id}/estado` | `PipelineStatus` (ver abajo) | vista de estado del pipeline |
| `GET /api/proyectos/{id}/eventos` | **SSE** (`text/event-stream`), `Last-Event-ID`, `: heartbeat` cada 15 s | sin compresión ni búfer |
| `GET /api/proyectos/{id}/progreso?despues=<seq>` | `{corriendo, eventos[], error, porcentaje}` | respaldo por polling (compatible con el front original) |
| `GET /api/proyectos/{id}/renders` | `[{nombre,url,bytes,creado_en}]` | |
| `POST /api/proyectos/{id}/etapas/{guion,segmentar,audio,imagenes,ensamblar}` | `{lanzado:true, job_id}` (202) | `409 STAGE_RUNNING`/`INVALID_TRANSITION`. Alias de nombres: `audio`=Voice, `imagenes`=Scenes |
| `POST /api/proyectos/{id}/exportaciones` | `{formatos:[{aspecto,resolucion?}], incluir_subtitulos?:boolean}` -> `{lanzado:true, job_id}` (202) | Deriva MP4 por formato de los PNG, WAV y tiempos existentes. El proyecto conserva su estado y su video maestro. |
| `POST /api/proyectos/{id}/correr-automatico` | `{force_approve?:false}` -> `{lanzado:true, job_id}` | |
| `POST /api/proyectos/{id}/cancelar` | `{ok:true}` | |
| `POST /api/proyectos/{id}/guion/aprobar` | `{version}` -> `{estado}` | síncrono |
| `GET/POST /api/proyectos/{id}/guion/memoria` | `GET ?version=` -> `{version, memoria, obsoleta}` (vista fusionada, solo lectura); `POST {version?}` -> `{lanzado:true, job_id}` (202) | contrato v8: memoria enriquecida del guion; el `POST` repite la extracción sin tocar el texto |
| `POST /api/proyectos/{id}/reabrir` | `{desde:"script"|"segment"|"voice"|"scenes"}` -> `{obsoletos:[...]}` | nuevo |
| `PATCH /api/proyectos/{id}/nodos/{nodo}` | `{texto_narracion?, concepto?}` | marca obsoleto lo afectado |
| `POST /api/proyectos/{id}/nodos` | `{texto_narracion, concepto?, despues_de?}` -> `{id}` | |
| `DELETE /api/proyectos/{id}/nodos/{nodo}` | `{ok}` | |
| `POST /api/proyectos/{id}/nodos/reordenar` | `{orden:[ids]}` | permutación exacta, `400` si no |
| `GET /api/proyectos/{id}/escenas`, `GET .../escenas/{nodo}` | resumen / `Beat` con `escena` | nuevo |
| `GET /api/proyectos/{id}/escenas/{nodo}/brief` | `?shot=single|before|after` -> `SceneBriefView` (contexto determinista + dirección vigente) | solo lectura, contrato v7 |
| `GET/PUT /api/proyectos/{id}/escenas/{nodo}/prompt` | `GET` -> `ScenePromptView` (brief, dirección, spec, prompts del director y del autor, avisos y revisiones); `PUT {direction}` -> `{lanzado:true, job_id, warnings, obsoletos, reensamblar, beat}` (202) | contrato v9: regenera SOLO la imagen con la dirección editada; la anterior queda en `historial` |
| `POST /api/proyectos/{id}/escenas/{nodo}/prompt/validar` | `{direction}` -> `DirectionCheck {direction, warnings, author_prompt}` | no guarda; los hallazgos son avisos |
| `POST /api/proyectos/{id}/escenas/{nodo}/rehacer` | `{narracion?:false, imagen?:true, voz?:true}` -> 202 `{lanzado, job_id, ...}` | rehace solo esa escena en orden narración, dirección e imagen, voz |
| `PUT /api/proyectos/{id}/escenas/{nodo}/narracion` | `{texto, regenerar_voz?:true, regenerar_imagen?:false}` -> 200 (sin job) o 202 | invalida solo el audio; la imagen se conserva salvo que se pida |
| `PUT /api/proyectos/{id}/escenas/{nodo}/voz` | `{voice_id:string\|null, regenerar?:true}` -> 200 o 202 | voz propia de la escena (catálogo de `/api/voces`); `null` vuelve a la del proyecto |
| `POST /api/proyectos/{id}/escenas/{nodo}/imagen/revertir` | `{revision}` -> 200 `{lanzado:false, warnings, obsoletos, reensamblar, beat}` | restaura una versión anterior; la vigente se archiva |
| `PUT /api/proyectos/{id}/escenas/{nodo}/spec` | `SceneSpec` (JSON) -> `SceneSubmitReport` | valida + autocorrige + captura si `?nivel=completo` |
| `POST /api/proyectos/{id}/escenas/{nodo}/validar` | `{nivel:"esquema"|"completo"}` -> `ValidationReport` | |
| `GET /api/proyectos/{id}/variantes` | `{idioma, versiones:[{idioma, estado: traduciendo\|listo\|error, proyecto?, nombre?, fase?, mensaje?}], idiomas:[…como en `salidas`], origen:{origen, idioma}\|null, disponibles:[idioma]}` | el mismo video en otros idiomas (proyectos vinculados que reutilizan las imágenes) |
| `GET /api/proyectos/{id}/salidas` | `{proyecto, estado, version, terminado, video, videos, trabajo, montaje, publicacion:{titulo, descripcion, hashtags, portada, completa, falta}, idiomas:[{idioma, proyecto?, nombre?, original, estado, fase?, video, trabajo, fallo, mensaje?}], huella}` | todo lo que el proyecto puede enseñar, original primero; `huella` cambia cuando cambia algo aunque lo haga otro proceso (MCP) |
| `POST /api/proyectos/{id}/variantes` | `{idioma, estado, proyecto?, ya_existia, trabajo?}` | cuerpo `{language: es\|en, translations?, start?}`; 2D o 3D (ids `s01` o `b01`); sin `translations` traduce el modelo local y responde `traduciendo` enseguida; `422` si en 2D faltan imágenes, el idioma es el mismo o la traducción sigue en el idioma original |
| `GET /api/proyectos/{id}/publicacion` | `{proyecto, limites:{hashtags_total, hashtags_del_tema, gancho, tope_comun_de_las_redes, titulo_max, redes[]}, portada:{ancho, alto, viewbox, existe, archivo}, guardada:{title, hashtags, hook, caption, portada}|null, entrega}` | propuesta de publicación del video: 3 hashtags del tema + 1 de gancho (tope = la red más estricta) y portada con la proporción del video; la portada se sirve en `/media/proyectos/{id}/publicacion/portada.png` |
| `PUT /api/proyectos/{id}/publicacion` | `{guardada, hashtags_en_orden, avisos, entrega}` | cuerpo `{title, hashtags[], hook, cover_svg?}`; `422` si no cumple los límites o la ilustración; deja copia en la carpeta de entrega |
| `POST /api/entrega/abrir` | `{ruta, abierta}` | abre en el Finder (o el explorador) la carpeta de entrega de videos (`[delivery]`, p. ej. `~/Documents/Ferimenty`); `404` si la entrega está apagada; `GET /api/salud` trae `carpeta_entrega` |
| `POST /api/proyectos/{id}/escenas/{nodo}/movimiento/vista-previa` | `{tiempos?:number[1..8], max_px?:256..1024}` -> `{tiempos, fotogramas:["data:image/jpeg;base64,..."], informe}` | solo `animated_html` con voz; no guarda nada; requiere Chromium |
| `POST /api/proyectos/{id}/nodos/{nodo}/regenerar-imagen` | `{modo?:"llm"|"plantilla"}` -> `{lanzado:true, job_id}` | nombre heredado |
| `POST /api/proyectos/{id}/nodos/{nodo}/regenerar-audio` | -> `{lanzado:true, job_id}` | heredado |
| `GET /api/trabajos/{job_id}` | `Job` | |
| `GET /media/proyectos/{id}/{png|audio|renders|publicacion}/{archivo}` | binario con `Range` | **solo loopback**; resolución por `ArtifactStore::resolve` |
| `GET /`, `/proyecto.html`, `/editor.html`, `/css/*`, `/js/*`, `/assets/*` | estáticos de `front/` con `Cache-Control: no-store` en desarrollo | |

`PipelineStatus` (usado por la vista de estado y por `get_project_status` de MCP):
```json
{
  "estado": "SEGMENTADO",
  "version": 12,
  "etapas": [
    {"etapa":"script","estado":"hecha","obsoleta":false},
    {"etapa":"segment","estado":"hecha","obsoleta":false,"detalle":"20 nodos"},
    {"etapa":"voice","estado":"en_curso","obsoleta":false,"progreso":{"paso":7,"total":20}},
    {"etapa":"scenes","estado":"pendiente","obsoleta":false},
    {"etapa":"assemble","estado":"pendiente","obsoleta":false}
  ],
  "nodos": [{"id":"b01","audio":"lista","escena":"capturada","obsoleto":false,"errores":0}],
  "job_activo": {"id":"a9d1...","etapa":"voice","iniciado_en":"2026-11-17T20:14:50Z"},
  "siguientes_pasos": ["Esperar a que termine la voz", "Luego POST /etapas/imagenes"]
}
```
`etapa.estado` ∈ `pendiente | en_curso | hecha | fallida | cancelada | bloqueada`.

### 3.9 Herramientas MCP (`adapter-mcp`)

Servidor `ferimenty`, sin estado de conexión (todo por `project_id`/`scene_id`/`job_id`), `inputSchema` JSON Schema 2020-12 con `additionalProperties:false`, salida `structuredContent` + resumen en `content`, errores de validación como resultado `isError:true` con `errors[{code,path,message,hint,fix}]`. Anotaciones `readOnlyHint/destructiveHint/idempotentHint` siempre. Transportes: **stdio** (por defecto; el comando `ferimenty mcp-stdio` para Claude Desktop) y **HTTP streamable en `127.0.0.1`** (`ferimenty serve --mcp-http`, token de portador local en `data/mcp-token`). Se reutiliza el catálogo de doc 11 §5.1, recortado al núcleo y con nombres alineados a los casos de uso:

| Herramienta | Entrada | Salida | Caso de uso |
|---|---|---|---|
| `create_project` | `{title, topic?, tone?, target_seconds, aspect, resolution?, subtitles?, style_preset?, language?, target_beats?, script_mode?, client_request_id?}` | `{project_id, state, state_version, next_steps[]}` | `ProjectService::create` |
| `list_projects` | `{}` | `{projects:[{project_id,title,state,updated_at}]}` | `list` |
| `get_project_status` | `{project_id}` | `PipelineStatus` (3.8) + `next_steps` | `status` |
| `delete_project` | `{project_id, confirm:true}` | `{ok}` | `delete` (destructiva) |
| `reopen_from` | `{project_id, stage}` | `{invalidated[], state}` | `reopen_from` |
| `run_stage` | `{project_id, stage}` | `{job_id, status:"queued"}` | `run_stage` (**LLM de Ferimenty**) |
| `run_all` | `{project_id, force_approve?}` | `{job_id}` | `run_all` |
| `get_job` / `cancel_job` | `{job_id}` | `{status, progress:{stage,pct,message}, result?, error?}` / `{ok}` | `get_job`, `cancel` |
| `write_script` | `{project_id, paragraphs:[{text, emotion, phase, emphasis?}], expected_version?}` | `{ok, script_version, report:{words,est_seconds,errors[],warnings[]}}` | `submit_script` (**LLM del cliente**) |
| `read_script` | `{project_id, version?}` | `{script_version, paragraphs[], approved}` | `get` |
| `approve_script` | `{project_id, script_version}` | `{state:"GUION_APROBADO"}` | `approve_script` |
| `define_beats` | `{project_id, beats:[{beat_id?, narration, concept, type, emotion, phase, characters?}]}` | `{ok, report}` | `submit_beats` |
| `list_scene_templates` | `{style_preset?}` | `{templates:[{id, for_types[], slots[], limits}]}` | `CatalogService::templates` |
| `submit_scene_spec` | `{project_id, scene_id, spec, level?:"schema"|"full", expected_version?}` | `{ok, validation:{stage,errors[],warnings[]}, spec_hash, auto_fixes_applied[], png_resource?}` | `submit_scene_spec` |
| `validate_scene` | `{project_id, scene_id, level}` | `ValidationReport` | `validate_scene` |
| `capture_scene_png` | `{project_id, scene_id, scale?}` | `{ok, png_resource, width, height, sha256, metrics}` | `capture_scene` |
| `get_scene_preview` | `{project_id, scene_id, max_px?<=768}` | contenido `image` base64 reducido | lectura |
| `regenerate_scene` | `{project_id, scene_id, mode:"llm"|"template"|"apply_spec", spec?}` | `{job_id}` o resultado | `regenerate_scene` |
| `list_scenes` | `{project_id}` | `[{scene_id, beat_id, status, stale, spec_hash, png_hash?}]` | `list_scenes` |
| `list_voices` | `{}` | `[{voice_id,name,language}]` | `CatalogService::voices` |
| `generate_voice` | `{project_id, voice_id?}` | `{job_id}` | `run_stage(Voice)` |
| `assemble_video` | `{project_id, subtitles?:"karaoke"|"none", parts?, formats?}` | `{job_id}` | `run_stage(Assemble)` |
| `export_project` | `{project_id, include:"png"|"mp4"|"all"}` | `{path}` dentro de `data/exports/` | export |

Ejemplo de llamada y de respuesta accionable:
```json
// tools/call submit_scene_spec
{"project_id":"3f2c...","scene_id":"s07","spec":{"schema_version":1,"scene_id":"s07","beat_id":"b07","template":"duo-dialogue","title":{"text":"LA PRIMERA VEZ QUE ENTRA EN CONTACTO CON UN VIRUS NUEVO"}, "...":"..."},"level":"full"}
// resultado (isError:true)
{"ok":false,"validation":{"stage":"schema","errors":[
  {"code":"text_overflow","path":"/title/text","message":"título de 11 palabras (máx. 7)","hint":"title.text a <= 5 palabras","fix":{"path":"/title/text","value":"PRIMER CONTACTO CON UN VIRUS"}}],
  "warnings":[]},"auto_fixes_applied":[],"spec_hash":null}
```
Recursos (`ttlMs` largo, orden determinista): `ferimenty://playbook/index`, `playbook/{e0..e7}`, `playbook/anti-patterns`, `schemas/scene`, `schemas/script`, `schemas/beats`, `templates/{id}`, `styles/{preset}`, `fonts/available`, `examples/scene/{type}`, `projects/{id}`, `projects/{id}/script|beats|words`, `projects/{id}/scenes/{sid}/spec|png|report`, `projects/{id}/video` (ruta local, no inline). Prompts: `make_story_video`, `write_script_for`, `plan_beats_for`, `design_scene`, `fix_scene`, `review_video`, `small_model_mode`. El contenido de recursos y prompts sale de `ferimenty-playbook` (fuente única, la misma que usa el LLM interno).

### 3.10 Configuración mínima (`ferimenty-config`, TOML)

```toml
# deploy/profiles/fake.toml   (CI y desarrollo sin dependencias)
[server]   bind = "127.0.0.1:8787"
[data]     dir = "./data"
[llm]      adapter = "fake"
[tts]      adapter = "fake"
[align]    adapter = "proportional"
[capture]  adapter = "fake"
[assembler] adapter = "fake"

# deploy/profiles/dev-mac.toml   (real en la Mac de 8 GB)
[llm]      adapter = "ollama"
           base_url = "http://127.0.0.1:11434"
           writer_model = "qwen3:4b-instruct-2507-q4_K_M"
           planner_model = "qwen3:4b-instruct-2507-q4_K_M"
           scene_model = "qwen3:4b-instruct-2507-q4_K_M"
           # illustration_model = "modelo-local:etiqueta" # opcional; hereda scene_model
           thinking_model = "qwen3:4b-thinking-2507-q4_K_M"   # opcional, solo ScriptWriter/Critic
           num_ctx = 8192
           thinking_budget_tokens = 2048
           keep_alive = "0"                                   # descargar tras cada etapa (8 GB)
[tts]      adapter = "say"   voice = "Monica"
[align]    adapter = "proportional"
[capture]  adapter = "chromium"  binary = "auto"   # busca tools/browsers/chrome-headless-shell, luego Brave, luego Chrome
[assembler] adapter = "ffmpeg"   binary = "ffmpeg"
[resources] heavy_slots = 1
[mcp]      stdio = true   http = false
```
Perfiles mixtos para los hitos: `media` (LLM y TTS fake, captura y ffmpeg reales) y `real`.

---

## 4. Proceso de trabajo en paralelo y propiedad (d)

### 4.1 Slices (agentes) y archivos que posee cada uno

**Propiedad exclusiva**: un archivo/carpeta pertenece a un solo slice. Nadie edita fuera de lo suyo; si necesita un cambio ajeno, lo pide con el proceso 4.4.

| Slice | Agente | Posee (exclusivo) |
|---|---|---|
| **A** | Arquitecto-integrador | `Cargo.toml` raíz, `rust-toolchain.toml`, `deny.toml`, `clippy.toml`, `rustfmt.toml`; `crates/ferimenty-ports/**`; `crates/ferimenty-domain/src/model/**`, `error.rs`, `events.rs`, `lib.rs`; `crates/ferimenty-config/**`; `crates/ferimenty/**` (bin); `crates/ferimenty-testkit/tests/arch.rs`; `scripts/**`; `deploy/**`; `docs/14-*` |
| **B** | Dominio | `crates/ferimenty-domain/src/logic/**` (`state.rs`, `hash.rs`, `catalog.rs`, `llm_text.rs`, `validate.rs`, `timeline.rs`) y `crates/ferimenty-domain/tests/**` |
| **C** | Escenas | `crates/ferimenty-scene/**`; `crates/ferimenty-playbook/assets/{schemas,templates,styles,symbols,examples,anti-patterns}/**`; `crates/ferimenty-playbook/src/**` |
| **D** | Render | `crates/ferimenty-render-plan/**`; `crates/ferimenty-adapter-ffmpeg/**`; `crates/ferimenty-adapter-align-proportional/**` |
| **E** | Persistencia | `crates/ferimenty-adapter-sqlite/**`; `crates/ferimenty-adapter-fs/**` |
| **F** | Aplicación | `crates/ferimenty-app/**`; `crates/ferimenty-testkit/src/**` y `tests/` excepto `arch.rs` |
| **G** | LLM | `crates/ferimenty-adapter-llm-ollama/**`; `crates/ferimenty-playbook/assets/prompts/**` |
| **H** | Medios | `crates/ferimenty-adapter-capture-chromium/**`; `crates/ferimenty-adapter-tts-say/**`; `crates/ferimenty-adapter-tts-http/**`; `tools/tts-sidecar/**` |
| **I** | HTTP | `crates/ferimenty-adapter-http/**` |
| **J** | Front | `front/**` (incluye `scripts/sync-brand.sh`, cedido por A) |
| **K** | MCP | `crates/ferimenty-adapter-mcp/**` |

Nota: `playbook/src` es de C pero `playbook/assets/prompts` es de G; `lib.rs` usa `include_dir!("assets")`, por lo que no hay edición compartida.

### 4.2 Hitos, dependencias, slices y criterios de salida

> **Estado: N0 hecho (2026-11-17)** - tag `contract-v1`, `CONTRACT_VERSION = 1`; decisiones y ambigüedades en `docs/contratos/NOTAS-N0.md`.
> **Estado: N1, N2a, N2b, N2c y N2d hechos (2026-11-17)**, integrados en `main` - tag `contract-v2`, `CONTRACT_VERSION = 2` (`PlanClip.transition/focus`, `ChatResponse.thinking_*`; ver `docs/contratos/CAMBIO-1.md`).
> **Estado: N3 y N4 hechos (2026-11-17)**. Casos de uso verificados con repositorio en memoria y con SQLite + FS. Captura, TTS y ffmpeg verificados con `FERIMENTY_IT_MEDIA=1`.
> **Estado: N5–N7 hechos**. `ferimenty serve` brinda API local, SSE reanudable, rangos y el front. `scripts/e2e.sh --profile fake --ui` verificó cuatro pantallas en Chromium a 390, 1100 y 1280 px. `ferimenty mcp-stdio` sirve 24 herramientas y el playbook. `ferimenty serve --mcp-http` monta MCP en el mismo servidor de loopback. El nuevo contrato Rust v3 se documenta en [CAMBIO-3](contratos/CAMBIO-3.md).
> **Estado: N8 y N9 verificados**. `scripts/ci.sh` completó HTTP y MCP con el mismo guion y MP4 simulado. El perfil de medios entregó 20 PNG y un MP4 1080×1920 H.264/AAC, con duración dentro de un fotograma, sin negro y con subtítulos presentes en tres muestras.
> **Estado: verificación real de N10**. El recorrido CLI con Ollama, voz del sistema, Chromium y ffmpeg pasó (13 escenas, MP4 de 87.4 s, 2508.39 s de reloj). Se verificó un segundo ensamblado del mismo proyecto por MCP. La creación y `run_all` conducidos por Ollama como cliente MCP se reportaron como ejecutados el 2026-11-18, sin registro de resultado en 15. Sin verificar: autoría completa del guion y de las escenas por un cliente MCP real, Claude Desktop real y el flujo completo por la UI con Ollama real. Consulta [los resultados N9/N10](15-verificacion-medios.md).
>
> **Resumen de hitos (2026-11-18):** N0 a N9 hechos; N10 hecho por CLI (criterio de salida cumplido: 92.31 % de escenas válidas al primer intento, un solo recurso pesado a la vez); el contrato vigente es v5 ([CAMBIO-5](contratos/CAMBIO-5.md)). El bundle Mac y el modo de guion razonado se añadieron después (ver [continuidad](continuidad.md)). El pendiente 3 de §9.3 (¿basta Qwen3-4B instruct como autor de escenas?) quedó respondido para la Mac de 8 GB: sí, con la tasa de N10 y la comparación de [16](16-evaluacion-twil-local.md); el límite es la ortografía de los títulos, que el validador no detecta.
> **Nota N4 (desviación de 0 / decisión 6):** la captura usa **CDP mínimo** (el navegador se lanza con `--remote-debugging-port` y se habla por WebSocket/TCP) y no `--screenshot`, porque el CLI `--screenshot` se cuelga en Brave 157 de esta Mac. Los PNG salen deterministas con Brave. Para producción y dorados con hash exacto conviene fijar `chrome-headless-shell` (`tools/browsers/`), que el adaptador prefiere si existe.

Un hito está **cerrado** cuando su criterio se cumple con el comando indicado en una máquina limpia (`git clone` + perfil indicado). El integrador (A) hace la integración en el orden listado. `cargo` implica `--workspace` salvo que se indique `-p`.

| Hito | Depende de | Slices | Entrega | **Criterio de salida (comando)** |
|---|---|---|---|---|
| **N0 Contratos y esqueleto** | - (requiere `rustup`) | A | Workspace con todos los crates vacíos compilando; tipos de 3.1-3.7 y traits de 3.5-3.6 escritos; `scene.schema.json` v1; `[workspace.dependencies]` completo; scripts `ci.sh`; `CONTRACT_VERSION=1`; tag `contract-v1` | `cargo build && cargo test -p ferimenty-domain` (round-trip serde de todos los tipos y de los JSON de ejemplo de este documento) y `scripts/ci.sh` verde |
| **N1 Dominio puro + fakes** | N0 | B, F (testkit), C (esquema/tipos de escena) | B: máquina de estados, hashes, catálogos, `llm_text`; F: `testkit` con `FakeLlm` (respuestas válidas por `LlmRole`), `FakeTts` (tonos), `FakeAligner`, `FakeCapturer` (PNG plano con `image`), `FakeAssembler`, `Memory*`, `FixedClock`; macros de conformidad | `cargo test -p ferimenty-domain -p ferimenty-testkit` (tablas de transición completas; corpus de `llm_text` con `<think>`, fences, `---`, `[sonido:]`, JSON truncado; cobertura de líneas del dominio >= 90 % con `cargo llvm-cov` opcional) |
| **N2a Escenas (lógica pura)** | N0 | C | `validate_spec`, `sanitize_svg`, `autofix`, `compile_to_html`, `fallback_spec`, 10 plantillas, ~20 símbolos SVG, `styles/simple-eficaz.json`, 6 specs de ejemplo válidas y 12 inválidas con su diagnóstico | `cargo test -p ferimenty-scene -p ferimenty-playbook` (cada spec inválida produce exactamente el `code` esperado; SVG con `<script>`, `foreignObject`, `href` externo, `style url()` rechazados; compilación determinista: mismo input -> mismo HTML byte a byte; HTML <= 150 líneas) |
| **N2b Plan de render** | N0 | D (render-plan, align) | Tiempos por beat desde `AlignedWord`/duración de audio; agrupación 2-4 palabras; `.ass`; argv de ffmpeg (clips por beat, concat, subtítulos, partes); alineación proporcional | `cargo test -p ferimenty-render-plan -p ferimenty-adapter-align-proportional` (duración total = suma de audios ± 1 frame; ningún grupo solapado; cada palabra aparece en el `.ass`; snapshot de argv) |
| **N2c Persistencia** | N0, N1 (suites) | E | SQLite (`PRAGMA user_version`, WAL, `version` optimista, JSON por columnas) y FS atómico | `cargo test -p ferimenty-adapter-sqlite -p ferimenty-adapter-fs` pasando **las mismas suites de conformidad que `MemoryRepository`** (create/get/list orden, `Conflict` en `save` con versión vieja, `mark_interrupted_on_boot`, `since(seq)` ordenado; `resolve` rechaza `../x` y `/etc/passwd`) |
| **N2d Cliente Ollama** | N0, N1 | G | `LlmBackend` real + prompts del playbook (escritor, crítico, segmentador, autor de escena, corrector) | `cargo test -p ferimenty-adapter-llm-ollama` contra servidor simulado (`wiremock`): stream NDJSON, `format` con schema, `think`, `keep_alive:0` en `unload`, cancelación en < 2 s, tope de tokens -> `truncated:true`. Prueba real opcional: `FERIMENTY_IT_OLLAMA=1 cargo test -p ferimenty-adapter-llm-ollama -- --ignored` |
| **N3 Casos de uso con fakes** | N1, N2a, N2b, N2c (puede arrancar con `Memory*` tras N1) | F | `app`: todos los traits de 3.6, ejecutor de etapas con un solo job por proyecto, cancelación entre beats, bucle de autocorrección, `EventBus`+`EventStore`, `SemaphoreGate`, `RuleSegmenter`, reintento de salida LLM inválida | `cargo test -p ferimenty-app` incluye el **e2e en proceso**: `create -> run_all(force_approve) -> estado ENSAMBLADO` con todos los fakes en < 5 s, secuencia exacta de eventos, `409` al lanzar dos etapas, cancelación a mitad deja lo hecho y no avanza el estado, editar narración marca obsoletos |
| **N4 Medios reales** | N2a, N2b, N0 (instalar ffmpeg + navegador) | H, D | `adapter-capture-chromium`, `adapter-ffmpeg`, `adapter-tts-say` | `cargo test -p ferimenty-adapter-capture-chromium -p ferimenty-adapter-ffmpeg -p ferimenty-adapter-tts-say -- --ignored` con `FERIMENTY_IT_MEDIA=1`: (1) captura de 3 specs semilla da PNG 1080x1920 con hash estable en dos corridas (con `chrome-headless-shell` fijado); (2) `say` produce WAV legible por `ffprobe` > 0.5 s; (3) ffmpeg ensambla 3 PNG + 3 WAV en MP4 con `ffprobe`: duración = suma ± 1 frame, flujo de audio y de video presentes, `.ass` quemado (`ffmpeg -filters` incluye `subtitles`). Spike previo de 1 día: confirmar `--headless=new --screenshot --dump-dom` con Brave **[VERIFICAR]** |
| **N5 HTTP + SSE** | N3 | I (y A para componer en `ferimenty serve`) | API de 3.8 completa + estáticos + `/media` | `scripts/e2e.sh --profile fake --http`: arranca `ferimenty serve --profile fake`, ejecuta con `curl` crear -> `POST /correr-automatico` -> `GET /eventos` (SSE leído con `curl -N` hasta `stage_completed` de `assemble`) -> `GET /renders` devuelve un MP4 (placeholder del fake) y todas las rutas de 3.8 responden con el código esperado (incluye `409`, `404`, `400` de reordenar) |
| **N6 Front** | N5 (contrato congelado en N0 permite maquetar con mocks desde N1) | J | Pantallas de la sección 7 con Zeedatik | `scripts/e2e.sh --profile fake --ui` (Brave/Chromium headless): capturas CDP a 390, 1100 y 1280 px de las 4 pantallas sin desborde horizontal; `node front/tests/contract.mjs` valida que cada `fetch` del front coincide con una ruta de 3.8; revisión manual del checklist de 07 §11 |
| **N7 MCP** | N3 (mejor tras N5 para compartir composición) | K | Servidor `rmcp` stdio + HTTP, recursos, prompts | `node scripts/mcp-smoke.mjs --profile fake` (cliente MCP mínimo por stdio): `tools/list` devuelve las de 3.9; el guion de prueba ejecuta `create_project -> write_script -> approve_script -> define_beats -> submit_scene_spec` (una inválida y una corregida) `-> generate_voice -> assemble_video -> get_job` hasta `succeeded`; además `npx @modelcontextprotocol/inspector --cli` lista herramientas **[VERIFICAR]** que se negocia la revisión de protocolo vigente (doc 11 §1) |
| **N8 E2E total con FAKES** | N5, N6, N7 | A (integra) | Todo compuesto en `ferimenty`; perfiles `fake` y `media` | `scripts/e2e.sh --profile fake` termina con código 0: proyecto creado por HTTP, pipeline completo, MP4 listado; **además** el mismo guion por MCP stdio. CI local verde (`scripts/ci.sh`). Sin red ni herramientas externas |
| **N9 MP4 real con LLM/TTS fake** | N4, N8 | A, H, D | Perfil `media`: LLM y TTS fake (voz de tonos o `say`), **captura Chromium y ffmpeg reales** | `scripts/e2e.sh --profile media` conserva el MP4 en su directorio de artefactos y comprueba con `ffprobe`: 1080x1920, H.264 + AAC, duración = suma de audios ± 1 frame, `>= 15` escenas, sin frames negros (`ffmpeg -vf blackdetect`), subtítulos presentes (muestreo de 3 fotogramas por diferencia con el mismo video sin `.ass`) |
| **N10 (FINAL) MP4 de punta a punta con Ollama real** | N9 + Ollama instalado y modelo descargado | A, G | Perfil `dev-mac`: Ollama real (Qwen3-4B instruct q4; thinking opcional con tope), `say`, Chromium, ffmpeg | `scripts/e2e.sh --profile real --prompt "<idea>" --seconds 60 --nodes 12` termina con 0: guion con score >= umbral (o `--force-approve`), >= 90 % de escenas válidas en <= 2 intentos (métrica `scene_first_try_rate` impresa), MP4 con las comprobaciones de N9, **picos de memoria** registrados (`/usr/bin/time -l`), nunca Ollama y Chromium vivos a la vez (`ResourceGate`). Repetir desde un proyecto nuevo con `scripts/e2e.sh --profile real --mcp` o Claude Desktop. [Prueba y alcance MCP](15-verificacion-medios.md#proyecto-nuevo-conducido-por-ollama-vía-mcp) |

### 4.3 Orden de integración y calendario de paralelismo

```
N0 (A solo) ──► N1: B ‖ F(testkit) ‖ C(esquema)
             ├─► N2a: C        ├─► N2b: D       ├─► N2c: E       ├─► N2d: G       (todos en paralelo tras N0/N1)
             └─► J puede maquetar con mocks del contrato 3.8 desde N1 (JSON estáticos en front/mocks/)
N3: F (con Memory*, luego con SQLite/FS de E; usa scene/render-plan reales)
N4: H + D ‖ N5: I + A ‖ N6: J (con servidor real) ‖ N7: K
N8: A  ──► N9 ──► N10
```
Orden de **fusión a `main`** (rama troncal, una rama por slice, PR pequeños): A(N0) -> B, F-testkit -> C, D, E, G -> F-app -> H -> I -> J -> K -> A(composición). Cada PR debe pasar `scripts/ci.sh` y no tocar archivos ajenos (comprobación: `scripts/check-ownership.sh <slice>` lista archivos modificados y los compara con la tabla 4.1; A lo escribe en N0).

### 4.4 Proceso de cambio de contrato

1. Solo A puede modificar `ports`, `domain/src/model`, `events.rs`, `error.rs`, `scene.schema.json` (con C como revisor del esquema).
2. Quien necesite un cambio abre un archivo `docs/contratos/CAMBIO-<n>.md` (qué, por qué, impacto por slice) y avisa a A; A lo aplica en un PR pequeño que **solo** toca contratos, sube `CONTRACT_VERSION` y todos rebasan.
3. Los cambios **aditivos** (campos opcionales con `#[serde(default)]`, variantes nuevas de enums marcados `#[non_exhaustive]`) no rompen a nadie; los incompatibles requieren migración de datos en E.
4. Dependencias nuevas: igual, solo A edita `[workspace.dependencies]`.

---

## 5. Estrategia de pruebas y CI local (e)

### 5.1 Pirámide

| Nivel | Qué | Dónde | Herramientas |
|---|---|---|---|
| Unitarias de dominio | Transiciones válidas/ inválidas (tabla completa 8x8), hashes de obsolescencia, `reopen_from`, `llm_text` con corpus (`tests/corpus/llm/*.txt`), score determinista del crítico, partes de video, límites de validación | `domain`, `scene`, `render-plan` | `cargo test`, `proptest` (permutaciones de `reordenar`, round-trip serde), `insta` (snapshots de HTML compilado y de `.ass`/argv) |
| Contratos de puertos | **Una suite común por puerto** escrita como macro en `testkit::conformance` y ejecutada contra el fake **y** contra cada adaptador real | `testkit` + cada adaptador | `conformance::repository_suite!(SqliteRepo::open_temp)`, `llm_suite!`, `tts_suite!`, `capturer_suite!`, `assembler_suite!`, `aligner_suite!`, `artifact_store_suite!` |
| Integración de adaptadores | Reales contra herramienta local; marcadas `#[ignore]` y activadas por variable (`FERIMENTY_IT_OLLAMA`, `FERIMENTY_IT_MEDIA`) | cada adaptador | `wiremock` para Ollama sin modelo |
| Aplicación | Casos de uso con todos los fakes y `FixedClock`; cancelación, concurrencia (un job por proyecto), autocorrección con `FakeLlm` que falla N veces | `app` | `tokio::test` |
| Adaptadores de entrada | HTTP con `axum::Router` + `tower::ServiceExt::oneshot` sobre `app` con fakes; MCP con cliente en proceso de `rmcp` | `adapter-http`, `adapter-mcp` | `tower`, `rmcp` client |
| E2E | `scripts/e2e.sh --profile fake|media|real` (N8-N10) | raíz | Bash, curl y Node. Media y real usan Python 3 y ffprobe. |
| Dorados visuales | PNG de las specs semilla (`tests/golden/*.png`); con `chrome-headless-shell` fijado: hash exacto; con otro navegador: diferencia perceptual <= 0.5 % | `capture-chromium` | `image` |

Contrato del **FakeLlm** (importa para todos): determinista, sin aleatoriedad; responde según `LlmRole` con salida **válida y estable** (guion corto con 6 oraciones, crítico `score 8.5`, segmentador con `nodos_objetivo` beats por oraciones, autor de escena eligiendo plantilla por `BeatType` desde ejemplos del `playbook`). Admite un modo `Scripted(Vec<Reply>)` para forzar errores (JSON truncado, plantilla inexistente, título largo) y probar el bucle de autocorrección. `FakeTts` genera una onda sinusoidal de duración `palabras / 2.7 s` (WAV real, legible por ffprobe). `FakeCapturer` pinta un PNG sólido del tamaño pedido con el hash de la spec en un píxel (hash estable, distinto por spec). `FakeAssembler` escribe un MP4 mínimo preconstruido (`testkit/assets/placeholder.mp4`, 1 s) para que los e2e de N5-N8 no necesiten ffmpeg.

### 5.2 CI local (`scripts/ci.sh`, corre en la Mac y luego en cualquier CI)

```bash
set -euo pipefail
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace              # incluye las cinco pruebas de arquitectura
cargo deny check                             # licencias (sin GPL/AGPL en el binario), advisories, bans, fuentes
python3 -I scripts/tests/test_copy_project.py # perfiles temporales y reapertura de SQLite
scripts/e2e.sh --profile fake                # desde N8
# opcionales (variables): FERIMENTY_IT_MEDIA=1 cargo test --workspace -- --ignored ; FERIMENTY_IT_OLLAMA=1 ...
```
`deny.toml`: licencias permitidas MIT/Apache-2.0/BSD/ISC/Unicode/MPL-2.0 (SQLite es de dominio público); `bans` impide `openssl` (se usa `rustls`) y `native-tls`; la guarda de licencias de modelos (TwIL no comercial, doc 03) **no aplica** hasta la capa web, pero `ModelProfile.license` se registra desde ahora.

### 5.3 Dockerfile multi-arch para la VPS (solo definir; no se construye en el núcleo)

`deploy/Dockerfile` (definición; se valida en un hito posterior a N10):

```dockerfile
# syntax=docker/dockerfile:1.7
FROM --platform=$BUILDPLATFORM rust:1-bookworm AS chef        # fijar versión exacta al crear
RUN cargo install cargo-chef --locked
FROM chef AS planner
WORKDIR /src
COPY . .
RUN cargo chef prepare --recipe-path recipe.json
FROM chef AS builder
WORKDIR /src
ARG TARGETARCH
COPY --from=planner /src/recipe.json recipe.json
RUN cargo chef cook --release --recipe-path recipe.json       # capa de dependencias en caché
COPY . .
RUN cargo build --release -p ferimenty

FROM debian:bookworm-slim AS runtime
RUN apt-get update && apt-get install -y --no-install-recommends \
      ffmpeg chromium fonts-liberation ca-certificates tini && rm -rf /var/lib/apt/lists/*
# ffmpeg de Debian incluye libass y libfreetype: verificar con `ffmpeg -filters | grep subtitles` en CI de imagen
RUN useradd -r -u 10001 ferimenty
COPY --from=builder /src/target/release/ferimenty /usr/local/bin/ferimenty
COPY front /opt/ferimenty/front
COPY deploy/profiles /opt/ferimenty/profiles
ENV FERIMENTY_PROFILE=/opt/ferimenty/profiles/vps-cpu.toml FERIMENTY_DATA=/data
VOLUME /data
USER ferimenty
EXPOSE 8787
HEALTHCHECK CMD ["ferimenty","doctor","--quiet"]
ENTRYPOINT ["/usr/bin/tini","--","ferimenty","serve"]
```
Construcción multi-arch: `docker buildx build --platform linux/amd64,linux/arm64 -t ferimenty:<ver> .` (en la Mac M1 el arm64 es nativo y amd64 va por QEMU, lento: compilar amd64 en el VPS o en CI). Sin Ollama ni modelos en la imagen (servicio aparte, doc 04 §8). Chromium en contenedor requiere `--no-sandbox` o `--cap-add=SYS_ADMIN`/perfil seccomp propio: decisión diferida con el plan de seguridad (doc 06); en el núcleo local se usa el sandbox normal del navegador.

---

## 6. Adaptadores reales y cómo elegirlos con este hardware (f)

Restricción: Mac M1 de 8 GB (~5-6 GB utilizables por procesos de usuario). **Presupuesto**: Qwen3-4B q4_K_M ~2.5 GB de pesos + KV de `num_ctx=8192` ~0.6-1 GB -> ~3.5 GB; Chromium headless ~0.3-0.5 GB; compilación Rust con `-j2`. **Nunca dos pesados a la vez** (`heavy_slots = 1`): LLM -> `unload` -> captura -> TTS -> ffmpeg.

### 6.1 LLM: Ollama por HTTP

- Cliente `reqwest` a `POST /api/chat` con `stream:true` (NDJSON, cancelable al soltar la conexión), `format: <JSON Schema>` para salida estructurada (guion es texto libre; crítico, segmentador y escena usan `format`), `options{num_ctx, num_predict, temperature, top_p}`, `keep_alive` (`"0"` tras la etapa; `"5m"` dentro de una etapa) y `POST /api/generate {keep_alive:0}` en `unload()`.
- Modelos: **`qwen3:4b-instruct-2507-q4_K_M`** (sin razonamiento; rápido; por defecto para los cinco roles) y **`qwen3:4b-thinking-2507-q4_K_M`** (razonamiento) solo para `ScriptWriter`/`Critic` si el usuario lo pide: `think:true`, `num_predict` = tope duro (`thinking_budget_tokens` 2048 + respuesta); al alcanzar el presupuesto, Ollama cierra el bloque de razonamiento y el mismo modelo continúa con lo ya razonado para producir la respuesta final. La aplicación registra `thinking_budget_reached` sin publicar el razonamiento. El usuario lo elige al crear el proyecto. El modo predeterminado sigue siendo `fast`. Ver [contrato y verificación del modo de guion](contratos/CAMBIO-4.md).
- Temperaturas (doc 02 §6.4): 0.2-0.4 estructura; 0.7 solo guion. Prefijo constante (estilo + plantillas) para aprovechar el caché de prompt de Ollama. Una escena por llamada.
- TwIL-8B (doc 03) **no cabe** en 8 GB junto a Chromium: se difiere; el `ModelProfile` (id, modelo, plantilla, `thinking`, licencia) ya permite añadirlo sin cambiar contratos.
- Pruebas sin instalar nada: `FakeLlm`; con `wiremock` el adaptador se prueba sin Ollama.

### 6.2 Captura PNG: Chromium headless por CLI (decisión)

| Opción | A favor | En contra | Veredicto |
|---|---|---|---|
| **CLI** (`chrome --headless=new --screenshot=… --window-size=W,H --force-device-scale-factor=S --hide-scrollbars --virtual-time-budget=2000 file:///…`) + `--dump-dom` para métricas | Cero crates; un proceso por escena = aislamiento y limpieza de memoria; fácil de sandboxear y de reproducir a mano; determinista con binario fijado | ~0.7-1.5 s de arranque por captura (2 lanzamientos con métricas); sin interacción | **Elegido** (20 escenas ≈ 30-60 s, aceptable; calibrar en N4) |
| CDP con `chromiumoxide` (async, tokio) | Un navegador para todas las escenas; `Page.captureScreenshot` y evaluación JS directa | Crate de mantenimiento irregular **[VERIFICAR]**, más memoria viva, conexión WebSocket y procesos zombis a controlar | Plan B detrás del mismo puerto `SceneCapturer` si el CLI no mide bien |
| Playwright/Puppeteer (node) | Maduro | Añade runtime node y descargas; contra la regla "Rust puro" | Descartado para el binario (sí para pruebas de front) |

Binario: orden de búsqueda `tools/browsers/chrome-headless-shell/**` (fijado, **para goldens y CI**) -> `FERIMENTY_CHROMIUM` -> Brave (`/Applications/Brave Browser.app/Contents/MacOS/Brave Browser`) -> Chrome/Chromium. Brave ya está en la Mac: sirve para desarrollo. Para producir el shell fijado: `npx --yes @puppeteer/browsers install chrome-headless-shell@stable --path tools/browsers` (~150-250 MB, arm64 disponible). Las **métricas del DOM** (desbordes, cajas en zona segura, fuentes cargadas) las escribe el script que el compilador inyecta en `<script type="application/json" id="fer-metrics">`; el adaptador las lee de `--dump-dom`. Las **métricas de píxeles** (imagen plana, recorte en bordes, contraste, legibilidad reducida a 576x1024) se calculan en Rust con `image` sobre el PNG. Aislamiento: perfil temporal (`--user-data-dir` en `tempfile`), `--disable-extensions --disable-gpu --no-first-run --disable-background-networking`, sin red (HTML y assets locales por `file://`), JavaScript solo el inyectado por el compilador (modo experimental: desactivado), timeout de 20 s y *kill* del grupo de procesos.

### 6.3 ffmpeg por CLI con libass

El adaptador ejecuta FFmpeg mediante `tokio::process::Command` con argumentos explícitos. Cada clip intermedio MOV guarda imagen H.264 y audio PCM a 48 kHz. El audio se ajusta al número de fotogramas del clip. Al unir la parte final, `asetpts=N/SR/TB` da a la pista PCM un reloj continuo y AAC se codifica una sola vez. El video se copia si sale sin subtítulos. Con subtítulos se quema el `.ass` al unir en una pasada H.264. Los MOV usan su propia extensión en la caché para distinguirlos de los antiguos intermedios MP4 con AAC. [Comandos de FFmpeg](../crates/ferimenty-render-plan/src/argv.rs).

### 6.4 TTS (investigación breve, 2026-11-17)

Estado de Pocket TTS (Kyutai, ~100M parámetros, CPU, clonación con muestra corta): **no existe un port Rust canónico**. Hay un port en **candle** (`pocket-tts-candle`, babybirdprd, con WASM y PyO3), otro en Rust con la librería XN (Laurent Mazare) y varios **exports ONNX** (KevinAHM; cuantizados INT8 de IgnitiveLabs y rxdtech), además de runtimes C++ (PocketTTS.cpp) y `sherpa-onnx` con bindings Rust. Un equipo que portó a candle reportó **desajustes numéricos** frente a PyTorch (orden de multiplicación de matrices, disposición RoPE) y los validó con tasa de error de palabras. Licencia de los pesos CC-BY-4.0 con acceso restringido por aceptación (revisar). Además, el soporte de **español** depende de las voces/paquete de idioma (doc 12 §3): no verificado en este plan.

Decisión por capas, ordenadas por riesgo:

1. **N4 (ya):** `adapter-tts-say` con `say -v Monica -o x.aiff` + `ffmpeg -ar 24000 -ac 1` a WAV. Cero descargas, español nativo, real en el Mac, suficiente para probar el pipeline y la sincronía. Voces de calidad "mejorada" (200-500 MB) opcionales desde Ajustes del sistema.
2. **Después de N10:** `adapter-tts-http` contra un **sidecar** local (`tools/tts-sidecar`, Python, `127.0.0.1`) que envuelva Pocket TTS (paquete `pocket-tts`) o Kokoro-ONNX/Chatterbox. Es lo más rápido de operar y deja la voz clonada para cuando exista la capa de consentimiento.
3. **Más adelante:** adaptador en proceso con ONNX (`ort`) usando un export INT8 de Pocket, **solo si** supera la prueba de A/B de doc 12 §6 y la validación por WER. El candle queda como alternativa con el riesgo numérico señalado.
Por todo ello el núcleo **no** depende de Pocket.

### 6.5 Alineación

Núcleo: `proportional` (reparto de la duración real del WAV entre palabras en proporción a sus caracteres, con pausas mínimas en signos de puntuación). Error típico de decenas de ms por beat corto (3-5 s): aceptable con grupos de 2-4 palabras. Mejoras diferidas: `ctc` (ONNX, `ort`) y `whisper-rs` con `ggml-small` (~470 MB; **no** coexistir con el LLM en 8 GB), con decorador `CascadeAligner` (doc 04 §5.1). El puerto ya devuelve palabras con tiempos locales, igual que el original.

---

## 7. Front (g)

### 7.1 Estructura de carpetas (reducción de 07 §8: sin generador, sin auth, sin i18n compleja)

```
front/
├─ index.html                 # Lista de proyectos
├─ proyecto.html              # Proyecto: estado del pipeline + guion + video
├─ editor.html                # Editor de timeline y regeneración de escenas
├─ css/
│  ├─ tokens.css              # COPIA EXACTA del kit Zeedatik (ruta de fuente ajustada); no se edita a mano
│  ├─ base.css                # COPIA del kit
│  └─ app.css                 # solo alias de rol y componentes (stepper, insignia, log, visor, tira de miniaturas)
├─ js/
│  ├─ nucleo/ api.js  sse.js  dom.js  errores.js  formato.js
│  └─ pantallas/ proyectos.js  nuevo.js  pipeline.js  guion.js  editor.js  escena-json.js
├─ assets/ fonts/inter-variable-latin.woff2  OFL-Inter.txt   icons/sprite.svg   logos/ (Zeedatik; Ferimenty cuando exista)
├─ mocks/                     # JSON estáticos del contrato 3.8 para maquetar antes de N5
└─ tests/ contract.mjs  shots.mjs
```
`scripts/sync-brand.sh` copia `_referencia/marca/Zeedatik-kit-de-marca/{css/tokens.css,css/base.css,fuente/*,favicons-og/*,logos/*}` a `front/` y ajusta solo `src: url("/assets/fonts/...")`; `_referencia/` no está versionado, así que el script se ejecuta una vez y **se versiona la copia**. Módulos ES nativos (`<script type="module">`), sin CDN, sin Bootstrap, sin build.

### 7.2 Cómo consume Zeedatik

Reglas de 07 §3 (se respetan tal cual): marfil `--color-ground`, texto `--color-ink`, **sin acento, sin degradados, sin sombras, sin divisores**; jerarquía por espacio y peso; texto >= `--text-small` (15 px); esquinas rectas (`--radius-control: 0`), `--radius-device` solo en el marco del visor; **un solo campo oscuro por página** (`--color-field`): el visor del video/escena o el panel de progreso, nunca ambos; movimiento mínimo y `prefers-reduced-motion`. `app.css` define solo alias (`--fer-surface: var(--color-ground-raised)`...) y componentes; **no define colores nuevos**. Estado del pipeline = texto + glifo SVG + peso/borde (07 §3.3), nunca solo color. Marca: nombre "Ferimenty" en el encabezado con el logo Zeedatik provisional (README: el logo de Ferimenty no existe).

### 7.3 Pantallas conservadas del StoryForge original (01 §4)

En el detalle del proyecto, «Ajustes del proyecto» muestra las decisiones de creación. «Editar detalles» permite cambiar la idea, duración, formato, densidad, profundidad, esfuerzo, motor, autoría, reglas, revisión, subtítulos y partes. El estilo y su acento, la voz base y los tonos del guion quedan fijos al crear el proyecto. El servicio de proyectos rechaza cambios a esos campos con `project_setting_locked`. Los turnos de diálogo tienen sus propias voces por escena. [Voces y turnos](contratos/VOZ-QWEN-TTS.md#voces-y-turnos-de-diálogo).

| Pantalla | Contenido | Endpoints |
|---|---|---|
| **Proyectos** (`index.html`) | Lista con nombre, `actualizado_en`, insignia de estado (texto + glifo), Borrar con confirmación; indicador de salud y adaptadores activos; botón "Nuevo proyecto" (diálogo: nombre, idea, duración, preset de estilo, aspecto, voz, nodos 8-60, umbral 5-10, máx. reescrituras, tonos, restricciones del catálogo + libre, subtítulos, partes — **todos se envían**) | `GET /api/salud`, `/api/proyectos`, catálogos, `POST /api/proyectos` |
| **Proyecto** (`proyecto.html`) | Cabecera (nombre, resumen, insignia, "Correr todo automático", editar detalles, borrar). **Vista de estado del pipeline** = pila de 5 tarjetas (Guion, Segmentación, Voz, Escenas, Ensamblado) con glifo de estado, botón habilitado según `estado`, y panel de progreso con barra y log monoespaciado alimentado por **SSE** (respaldo a polling a 2-3 s tras 3 fallos; se **re-adjunta al recargar** consultando `/estado` y `Last-Event-ID`, corrigiendo la carencia del original). **Carrusel de guion** con versiones, score y comentarios del crítico, insignia "mejor score"/"aprobada" y botón "Aprobar esta versión" con aviso si score < umbral. Video: `<video>` con la última versión, partes y versiones anteriores | `/api/proyectos/{id}`, `/estado`, `/eventos`, `/etapas/*`, `/guion/aprobar`, `/renders` |
| **Editor** (`editor.html`) | Tira horizontal de miniaturas PNG (`/media/.../png/<nodo>.png?t=hash`) con salto directo; tarjeta de nodo: id, mover izquierda/derecha, borrar, imagen + "Regenerar escena", textarea de narración, **panel de spec de escena** (JSON editable con "Validar" que muestra `errors/warnings` con `hint`, "Aplicar y capturar"; plantilla de respaldo con un clic), `<audio>` + "Regenerar audio", "Agregar nodo después". Marca de **obsoleto** en audio/escena cuando la narración cambió. "Renderizar de nuevo" lanza `ensamblar`. Atajos de teclado y autoavance (no existían en el original) | `/escenas/*`, `/nodos/*`, `/etapas/ensamblar`, `/eventos` |
| **Ajustes/estado** (sección de `index.html`) | Qué adaptadores están activos y qué herramientas faltan (`/api/salud.tools`), con el comando para instalarlas | `/api/salud` |

Lo que el original **no** hacía y se añade sin ampliar alcance: mostrar personajes y duración total real, aviso de desviación de duración como elemento propio (evento `warning`), reanudar el seguimiento al recargar, y el editor de spec JSON de escena.

---

## 8. Qué instalar en la Mac y qué puede esperar (h)

Estado verificado: **sí** docker, node, python3, sqlite3, Brave; **no** cargo/rustc, ollama, ffmpeg, mongod. Los tamaños son orientativos (comprobar al instalar); espacio libre ~38 GB sobra.

| Cuándo | Herramienta | Comando | Tamaño aprox. | Para qué |
|---|---|---|---|---|
| **Antes de N0** | Rust (rustup, estable) | `curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs \| sh -s -- -y --profile minimal -c rustfmt,clippy` | ~1-1.5 GB con caché | Compilar |
| Antes de N0 | Herramientas de compilación Apple | `xcode-select --install` (si falta) | ~1-2 GB | Linker (SQLite `bundled` compila C) |
| N0 | cargo-deny | `cargo install cargo-deny --locked` | ~100-200 MB de compilación temporal | `deny check` |
| N0-N1 (opcional) | cargo-llvm-cov / cargo-nextest | `cargo install cargo-llvm-cov cargo-nextest --locked` | ~300 MB | Cobertura y velocidad |
| **N4** | ffmpeg con libass | `brew install ffmpeg` (si no hay Homebrew: instalarlo antes) | ~0.5-1 GB con dependencias | Ensamblado, WAV, ffprobe |
| N4 | Navegador de captura fijado | `npx --yes @puppeteer/browsers install chrome-headless-shell@stable --path tools/browsers` | ~150-250 MB | Dorados y CI (Brave sirve para desarrollar) |
| N4 | Voz española de macOS | ya incluida (`say -v '?' \| grep es_`); opcional mejorada en Ajustes del Sistema | 0 (200-500 MB si mejorada) | TTS inicial |
| N7 | MCP Inspector | `npx --yes @modelcontextprotocol/inspector` (bajo demanda) | ~100 MB en caché npm | Probar MCP |
| **N10** | Ollama | `brew install ollama` o la app de ollama.com; `ollama serve` | ~0.4-0.6 GB | LLM local |
| N10 | Modelo principal | `ollama pull qwen3:4b-instruct-2507-q4_K_M` | ~2.5 GB | Guion, crítico, segmentación, escenas |
| N10 (opcional) | Modelo con razonamiento | `ollama pull qwen3:4b-thinking-2507-q4_K_M` | ~2.5 GB | Guion con thinking acotado |
| Después | Sidecar TTS (Pocket/Kokoro) | `python3 -m venv tools/tts-sidecar/.venv && pip install …` | 0.3-1 GB | TTS de mayor calidad |
| Después | `whisper-rs` + `ggml-small`, `ort`/CTC | por *feature* | ~0.5 GB | Alineación mejor |
| Mucho después | Docker buildx multi-arch, MongoDB | Docker ya está | varios GB | Despliegue y adaptador Mongo |

**Puede esperar:** Ollama y los modelos (hasta N10; N0-N9 se hacen con fakes), ffmpeg y el navegador fijado (hasta N4), todo lo de TTS clonado, Mongo, Docker. Mientras Ollama corre (~3.5 GB) conviene **no compilar** (usar `cargo build -j2` o cerrar el servidor con `ollama stop`) y cerrar Brave: 8 GB no alcanzan para compilar, LLM y navegador a la vez.

---

## 9. Riesgos y lo que se difiere explícitamente (i)

### 9.1 Riesgos del núcleo

| # | Riesgo | Probabilidad / impacto | Mitigación |
|---|---|---|---|
| 1 | Un LLM de 4B produce specs inválidas o monótonas | Alta / medio | Enums cerrados + JSON Schema como gramática + autofix determinista + plantilla de respaldo + máscara de variedad por código; métrica `scene_first_try_rate`; el pipeline **nunca** falla por una escena (usa respaldo) |
| 2 | Memoria de 8 GB (LLM + Chromium + compilación) | Alta / alto | `ResourceGate` con 1 slot, `keep_alive:0`, `num_ctx` 8192, captura una escena a la vez, compilar con el LLM descargado |
| 3 | Headless de Brave se comporta distinto o no soporta algún flag | Media / medio | Spike en N4; `chrome-headless-shell` fijado para goldens y CI; `chromiumoxide` como plan B |
| 4 | Fuentes y render no deterministas entre máquinas | Media / bajo | Fuentes embebidas (`@font-face` a `assets/fonts`), `document.fonts.ready` antes de capturar, binario fijado; goldens perceptuales con otro navegador |
| 5 | `say` no tiene la calidad ni la prosodia deseadas | Media / bajo (solo calidad) | Está tras el puerto; sidecar y Pocket más adelante; duración real se mide siempre del WAV |
| 6 | `rmcp` o la revisión de MCP cambian | Media / medio | Adaptador fino; fijar versión en `Cargo.lock`; probar con Inspector y Claude Desktop en N7 **[VERIFICAR]** |
| 7 | Contratos mal pensados bloquean a varios slices | Media / alto | N0 corto y revisado por todos; cambios aditivos por defecto; proceso 4.4 |
| 8 | Diferencia SQLite vs futuro Mongo | Baja / medio | Suites de conformidad del puerto; dominio sin funciones de motor |
| 9 | Inyección por contenido leído por el LLM del cliente MCP | Media / medio | Validación y saneamiento idénticos para toda entrada; rutas solo por `ArtifactStore::resolve`; `delete`/`reopen` con confirmación; bind a loopback |
| 10 | Cancelación a mitad de proceso externo deja procesos huérfanos | Media / bajo | Grupo de procesos con `kill_on_drop`, timeouts, limpieza de temporales al arranque |
| 11 | Orden voz/escenas: doc 02/04 hablan de pistas paralelas; el núcleo es secuencial por beat | Baja / bajo | El modelo (`audio` y `escena` independientes por beat, hashes separados) permite paralelizar después sin cambiar contratos |
| 12 | Inconsistencias entre documentos (p. ej. 02 usa `words.json` global y 11 "voz primero"; el núcleo usa audio por beat como el original) | Baja / bajo | Este documento manda para el núcleo; al integrar la capa web se reconcilia |

### 9.2 Diferido (no se construye en este plan; los puertos lo permiten)

Cuentas, login, contraseñas, OTP y TOTP, sesiones, CSRF y rate limit; correo (`Mailer`) y proveedores; cuotas, planes, facturación; legal (aceptaciones, menores, denuncias, DMCA, voz clonada con consentimiento); cola distribuida (`JobQueue` con leases), workers remotos, API interna y `contract`/`tls`; mTLS y CA interna; MongoDB y su adaptador; S3/`ObjectStore`; SSE autenticado multiusuario y anuncios; panel de administración; observabilidad completa (solo `tracing` a consola); TwIL-8B y modelos no comerciales; Pocket TTS en proceso; alineación CTC/whisper; dos pistas paralelas voz/escenas; presets `hud-dark`, `flat-night`, `comic-warm` (se añaden como datos tras N10); música/SFX y `sidechaincompress`; capas `art`/`text` separadas; entrega de PNG sueltos en zip; i18n del front; páginas públicas, SEO y landing; Dockerfile construido (solo definido en 5.3); VLM revisor de capturas.

### 9.3 Pendientes que no bloquean el núcleo pero conviene decidir pronto

1. Confirmar la voz `say` por defecto (Mónica vs Paulina) y si se acepta como voz de prueba del MVP local.
2. Aprobar la decisión de **audio por beat** (sección 0, punto 2) frente a `voz.wav` global del doc 02.
3. Confirmar que Qwen3-4B instruct basta como autor de escenas; si la tasa de primer intento < 70 % en N10, evaluar un modelo de código pequeño para nivel 2 o más ejemplos few-shot antes de subir de modelo.
4. Logo y favicons de Ferimenty (no existen); se usa Zeedatik provisional.
