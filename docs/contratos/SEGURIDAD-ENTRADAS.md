# Seguridad de entradas del flujo local (ENT-1 a ENT-3)

Estado: implementado y probado en el flujo local (HTTP, MCP, CLI, front, Chromium, FFmpeg, `say`, SQLite). No cambia el contrato de la API: solo añade rechazos `SCHEMA_INVALID` (HTTP 422) con `message` y `hint` donde antes había un tope de 128 KiB por petición y nada más. Método: skill `security-hardening-planner` (IN-01, IN-02, IN-03, IN-06, IN-08, IN-10 de `references/01-entradas-y-datos-externos.md`) y [06](../06-plan-de-seguridad.md) §4.4 y §4.5.

## Qué ya estaba bien (no se tocó)

SQL parametrizado, front sin `innerHTML`, CSP estricta del front y `nosniff`, tope de 128 KiB por petición, validación de `Host`/`Origin` y token Bearer en MCP HTTP, `PathDenied` en el adaptador de archivos, `say` con el texto por stdin, `esc()`/`ident()` en `ferimenty-scene/src/compile.rs` y el sanitizador SVG con allowlist.

## Tabla de controles

| ID | Control | Dónde vive | Criterio de verificación | Evidencia |
|---|---|---|---|---|
| ENT-1 | Un solo punto de validación y normalización de entradas externas, reutilizado por HTTP, MCP y CLI (los tres llaman a los mismos servicios de la app). Límites por campo, rechazo de NUL y caracteres de control, marcas bidi e invisibles eliminadas del texto de pantalla y rechazadas en identificadores, NFC, recorte, ids ASCII. Error `SCHEMA_INVALID`/422 con `code`, `path`, `message` y `hint`. Se valida al escribir, nunca al leer | `crates/ferimenty-domain/src/logic/input.rs`; aplicado en `ferimenty-app` (`project_svc.rs`, `pipeline_svc.rs`, `edit_svc.rs`, `core.rs::load`) | Cada campo de la tabla de límites rechaza lo que excede con `too_long`/`too_many` y una pista; NUL y controles dan `control_char`; ids con `..`, `/`, `%`, bidi dan `bad_id`; un proyecto guardado con textos de 50 000 caracteres sigue abriéndose y editándose en lo demás; los límites solo bajan con `FERIMENTY_LIMIT_*` | `cargo test -p ferimenty-domain --lib -- logic::input`; `cargo test -p ferimenty-app --test security_inputs` (8 pruebas); `node scripts/security-http.mjs` (HTTP 422 y MCP `isError`) |
| ENT-2 | HTML de escena endurecido: meta CSP cerrada con scripts autorizados por hash; sin `--allow-file-access-from-files` ni `<base>` de `file://`; `esc()` escapa también `'`; `href` de `<use>` escapado; todo atributo entre comillas dobles | `ferimenty-domain/src/logic/csp.rs`; `ferimenty-scene/src/compile.rs`; `ferimenty-render-plan/src/motion.rs` (`animate_html` añade los hashes del runtime); `ferimenty-adapter-capture-chromium/src/lib.rs` | Ningún `<script>` ni `on*` ajeno se ejecuta aunque falle un escape (control sin CSP lo demuestra); `fetch('file:///...')` falla aun con JS activo; ambos motores siguen capturando; un campo de texto nuevo en `SceneSpec` queda cubierto sin tocar nada | `cargo test -p ferimenty-scene --test security`; `FERIMENTY_IT_MEDIA=1 cargo test -p ferimenty --test security_media -- --ignored --test-threads=1` (5 pruebas); `FERIMENTY_IT_MEDIA=1 cargo test -p ferimenty-adapter-capture-chromium -p ferimenty --test media --test motion_media -- --ignored` |
| ENT-3 | Regresión con cargas maliciosas en cada destino (lista abajo) y script que corre todo y falla ante regresión | `scripts/check-security.sh` (integrado en `scripts/ci.sh`) | `scripts/check-security.sh` termina con `OK`; si una guarda estática o una prueba falla, sale con código distinto de 0 | Sección «Cargas y destinos» |

### Límites por campo (ENT-1)

Constantes en `InputLimits::DEFAULT`; unidad: caracteres tras NFC. Se pueden **bajar** (nunca subir) con `FERIMENTY_LIMIT_<CAMPO>` al arrancar el binario (`FERIMENTY_LIMIT_IDEA_CHARS=2000`).

| Campo | Tipo de texto | Límite |
|---|---|---|
| `nombre` del proyecto | una línea | 120 |
| `prompt_inicial` (idea) | bloque | 12 000 |
| `ajustes.restricciones_guion` (indicación libre) | bloque | 1500 |
| párrafo del guion enviado por un cliente | bloque | 6000 (hasta 200 párrafos, 80 000 en total y 20 énfasis de 60) |
| narración de un beat | bloque | 3000 |
| concepto de un beat | una línea | 160 |
| nombre de personaje, lugar u objeto | una línea | 60 (12 personajes por beat) |
| beats por envío | cantidad | 200 |
| `user_note` de la dirección de escena | bloque | 400 (antes se truncaba en silencio) |
| resto de textos de la dirección de escena | bloque / línea | 600 / 200, `cast` 6, `props` 8, `must_show` 8 |
| ids (proyecto, token de estilo, slugs) | ASCII `[A-Za-z0-9._-]` | 64; sin `..` ni punto inicial |
| id de beat | `b` + dígitos | `b1`..`b999999` |
| idioma | ASCII | 16 |
| nombre de voz | una línea | 80; muestra de voz: ruta relativa sin `..`, `:`, `\`, `%` |
| tonos y restricciones de catálogo | cantidad | 16 |
| spec de escena (JSON) | bytes | 2 097 152 |
| duración objetivo, nodos, umbral, iteraciones | rango | ya validados (30..=600, `nodos_objetivo` 3..=200, `densidad.segundos` 1,5..=30, ...) |

Reglas de texto: se rechazan `\0` y los demás caracteres de control (`Cc`), salvo `\n` y `\t` en bloques; `\r\n` pasa a `\n`; se eliminan marcas bidireccionales (`U+202A-202E`, `U+2066-2069`, `U+200E/F`, `U+061C`), espacios de ancho cero, `U+FEFF` y caracteres «tag» (`U+E0000..`); NFC; las líneas colapsan espacios. El texto con marcado (`<script>`, `'; DROP`, `$(...)`) **no** se altera: se guarda tal cual y cada destino lo emite inerte (escape, parámetros, argv, `textContent`).

### Cargas y destinos (ENT-3)

Cargas: `<script>alert(1)</script>`, `"><img src=x onerror=...>`, `</svg><script>`, `'; DROP TABLE projects;--`, `../../etc/passwd`, `%2e%2e%2f`, NUL y controles, marcas bidi, cadenas enormes, `{\an8\fs500}`, `$(touch /tmp/x)`, `; rm -rf /`, `file://`, `javascript:`, JSON con campos desconocidos.

| Destino | Prueba | Qué demuestra |
|---|---|---|
| Texto de la imagen (HTML) | `ferimenty-scene/tests/security.rs` | Cada campo de texto libre de las 6 specs de ejemplo con 18 cargas: ≥ 100 compilaciones, un solo `<script>` (el constante), sin etiquetas nuevas, atributos solo con comillas dobles, ningún `on*`, `href` solo `#id` |
| Texto de la imagen (Chromium real) | `ferimenty/tests/security_media.rs` (`FERIMENTY_IT_MEDIA=1`) | El DOM medido no cambia con las cargas; con un escape roto simulado (script y `onerror` crudos) la CSP los bloquea y el control sin CSP sí los ejecuta; un script que intenta leer `file:///etc/hosts` falla; con la bandera antigua el mismo script sí lee (control); el motor animado conserva su runtime |
| SQLite | `ferimenty-adapter-sqlite/tests/conformance.rs::sql_injection_payloads_...` | 7 cargas como texto y como id vuelven idénticas; las tablas siguen |
| Archivos | `ferimenty-adapter-fs/tests/conformance.rs::hostile_...` | `..`, absolutas, `\`, NUL, `%2e%2e%2f` (no se decodifica: nombre corriente dentro del proyecto). En Unix se prueba el rechazo de enlaces ya presentes bajo la raíz de confianza, incluso en carpetas intermedias. Una ruta devuelta por `resolve` puede cambiar si otro proceso la sustituye después de verificarla. |
| Subtítulos ASS | `ferimenty-render-plan/src/captions.rs` (`hostile_words_...`) | Ninguna palabra abre un bloque `{...}` propio, ni añade secciones o eventos, ni deja controles o bidi |
| argv de FFmpeg | `ferimenty-render-plan/src/argv.rs` (`hostile_paths_...`, `a_newline_in_a_path_...`) | Rutas con `$(...)`, `;`, comillas viajan como un solo argumento; el filtro `subtitles` queda escapado en dos niveles; un salto de línea no añade directivas a la lista `concat` |
| `say` | `ferimenty-adapter-tts-say/tests/security.rs` (binarios falsos) | El texto solo va por stdin; la voz solo puede ser una instalada; se neutralizan los comandos `[[...]]` de `say` |
| Servicios (HTTP, MCP, CLI) | `ferimenty-app/tests/security_inputs.rs` | Rechazos 422 con pista; markup guardado como texto inerte; bidi eliminado; proyectos antiguos siguen abriéndose; campos desconocidos ignorados y nunca asignados |
| HTTP y MCP reales | `scripts/security-http.mjs` | 117 comprobaciones contra el binario, incluidos los límites de idea y párrafo con caracteres Unicode: cargas inertes con `application/json` y `nosniff`, rechazos 422/413/400, ids y rutas `/media` con traversal, MCP stdio con los mismos rechazos |
| Front | `front/tests/security.mjs` (+ `contract.mjs`) | Las cargas entran como nodo de texto; `on*` solo como función; `href`/`src` con `javascript:`, `data:`, `file:`, `//host` se descartan |

Guardas estáticas de `scripts/check-security.sh`: sin `--allow-file-access` fuera de pruebas, sin `script-src 'unsafe-*'`, sin procesos lanzados por un shell, sin APIs de HTML en el front.

## Decisiones y desviaciones

- **JavaScript no se desactiva** en Chromium (a diferencia de REN-04 de 06): el motor estático lo necesita para medir el DOM (`window.__scene`) y el animado para `__setTime`. En su lugar, CSP por hash: solo corren los scripts constantes del compilador; el resto, no. Las peticiones bloqueadas no se registran (diferido, ver abajo).
- **Se quita `--allow-file-access-from-files` y la inyección de `<base href=file://...>`**: el HTML es autocontenido (fuentes del sistema, símbolos en línea, sin `url()` ni `@font-face`), así que ningún recurso local lo necesitaba. `assets_dir` sigue en el puerto pero ya no se usa.
- **Campos desconocidos en JSON**: se ignoran (no se rechazan) en los DTO de escritura, porque el contrato es aditivo y los clientes antiguos o nuevos no deben romperse. La prueba demuestra que no se asignan. `ExportVideos` y `SceneDirection` ya los rechazaban.
- **Bidi**: se elimina del texto de pantalla (nombres, ideas, narración); en identificadores se rechaza. No hay aviso en `create`; en `write_script` se devuelve el aviso `invisible_removed`.
- **No se normaliza a NFKC**: cambiaría texto legítimo (ligaduras, ancho completo en japonés). NFC basta para comparar nombres; los identificadores son ASCII.
- **Dependencia**: `unicode-normalization 0.1.26`, ya presente en `Cargo.lock` (la usa `url`); `cargo deny check` sigue pasando. Entrada nueva en la tabla de `arch.rs`.
- El validador de `ferimenty-scene` conserva sus propios límites (título 64, chip 28, SVG 16 KiB); ENT-1 añade solo el tope de 64 KiB del JSON completo.

## Diferidos (no se implementan aquí)

| Control | Disparador | Nota |
|---|---|---|
| Prompt injection en la idea y la indicación libre (PI-01, PI-02, PI-08) | Activar el modo «LLM anfitrión» con cliente MCP no confiable, o abrir la web al público | La salida del LLM ya se valida por esquema y catálogo (la spec JSON no admite etiquetas ni URLs). En modo LLM anfitrión, tratar la idea, `restricciones_guion` y `user_note` como datos no confiables: delimitadores en el prompt, sin herramientas ni red para el LLM interno, corpus de inyecciones en CI |
| Validación de la subida de muestras de voz (VOZ-xx, VAL-07) | **Cumplido en el contrato v14 (2026-11-25), conciliado el mismo día.** La clonación se activó con Qwen3-TTS y `CatalogService::clone_voice` (`crates/ferimenty-app/src/voice_svc.rs`) valida consentimiento y metadatos, tamaño y firma del archivo por contenido (no por extensión ni `Content-Type`), tope de 3 voces propias, y decodifica con FFmpeg a WAV mono (duración 3 a 60 s) con temporales que se borran siempre; el almacén de voces queda fuera del árbol servido. Pruebas: `cargo test -j2 --locked -p ferimenty-app --test voice_clone` y `FERIMENTY_IT_MEDIA=1 cargo test -p ferimenty --test voice_media -- --ignored` ([CAMBIO-14](CAMBIO-14.md)) | Sigue diferido lo que aún no existe: el procesado en contenedor aislado sin red (06 VOZ-03), cifrado en reposo (VOZ-05), auditoría (VOZ-06) y la revisión del abogado de la atestación |
| Registro de peticiones bloqueadas del navegador (REN-08 completo) | Render en contenedor (06 REN-01) | Intercepción por CDP `Fetch.enable` además de la CSP |
| Fuzzing del sanitizador SVG con `cargo fuzz` / `proptest` | Abrir el nivel 2 (`spec_con_fragmento_svg`) por defecto | Hoy hay corpus fijo (n2a) y la prueba genérica de ENT-3 |
| Límites por plan o por cuenta | Llegada de la web con cuotas (CUO-xx) | Los límites actuales son por campo, no por consumo |

## Cómo reproducir

```
export PATH="/opt/homebrew/opt/rustup/bin:/opt/homebrew/opt/ffmpeg-full/bin:$PATH"
scripts/check-security.sh                    # rápido, sin navegador
FERIMENTY_IT_MEDIA=1 scripts/check-security.sh   # con Chromium real (Brave en macOS)
```

### PNG en arte cinematográfico · 2026-12-14

El saneador de arte cinematográfico acepta únicamente `image` autocerrada con ancho, alto y `href` de tipo `data:image/png;base64,`. Decodifica el PNG con límite de 2048 píxeles por lado y 32 MiB de asignación del decodificador. Rechaza APNG, limita los píxeles decodificados a 16 MiB por imagen y recodifica a RGBA8 antes de guardar. Máximo cuatro capas por dibujo expandido. Solo el HTML con estas capas usa `img-src data:`. Los proyectos vectoriales conservan `img-src 'none'`. Se mantienen el bloqueo de red y los hashes de scripts. Las coordenadas de revisión se transmiten como JSON a una función fija de Chromium.
