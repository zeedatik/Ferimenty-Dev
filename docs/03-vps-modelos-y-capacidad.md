# 03 - VPS, modelos y capacidad para Ferimenty

Fecha de la investigación: 2026-11-16 (revisado 2026-11-17). Esta versión SUSTITUYE los supuestos de la anterior: ya **no hay render de video animado (Hyperframes)** ni servidor dedicado.

## 0. Cómo leer este documento

- **[V]** Leído en una fuente durante la investigación (enlaces en la sección 11). Casi todas son páginas de terceros; solo la tabla de precios de Hetzner es oficial. "[V]" significa "lo leí", no "confirmado por el fabricante": comprobar en la web oficial antes de contratar.
- **[E]** Estimación propia, razonada (ancho de banda de memoria / tamaño del modelo, etc.). No es una medición. Se valida con el plan `08-plan-de-benchmarks.md`.
- **[C]** Conocimiento previo, no re-verificado en esta sesión.

## 1. Alcance nuevo y consecuencia principal

Decisiones del usuario que cambian el diseño:

- Cada momento clave es **una imagen estática**: un LLM de código pequeño escribe HTML/CSS/SVG, Chromium headless lo captura como PNG, y **ffmpeg** ensambla PNG + audio + subtítulos. No hay render de video animado.
- Ferimenty es la opción **barata y sin límite "de momento"** para creadores de videos con IA; objetivo **~10 usuarios simultáneos con cola asíncrona**.
- VPS normal (no dedicado). Contenedores Docker (Rust) para front, back y módulo IA, más proxy y Mongo.
- **Producción en un solo VPS**: todo (proxy, front, back, Mongo, workers de IA) en contenedores del mismo host. La Mac del dueño se usa solo para desarrollo y pruebas (perfil `dev-mac`); el código debe ser portable (Linux x86_64/ARM y macOS para desarrollo).
- **Toda comunicación va cifrada (TLS)**, también la interna entre contenedores (mTLS con una CA interna propia, doc 04 §1.2 y doc 06).

Conclusión: el cuello de botella sigue siendo la **decodificación del LLM de código** (limitada por ancho de banda de memoria). Chromium haciendo un screenshot (0.3-1.5 s por escena [E]) y ffmpeg con imágenes fijas (`-tune stillimage`, 10-30 s por minuto de video [E]) casi no pesan. El render de video desapareció, y con él el riesgo de Chromium 147+/`beginFrame`. Lo que decide el hardware es **tokens/s de LLM por euro**.

## 2. Modelos

### 2.1 LLM de guion (decidido)

- **Qwen3-4B-Instruct-2507 Q4_K_M** (modo rápido, ~2.5 GB, Apache 2.0 [C]).
- **Qwen3-4B-Thinking-2507 Q4_K_M** con tope de razonamiento (`num_predict` total ~2.5k y corte del stream al superar ~1k tokens de `thinking`, cerrando el razonamiento parcial y continuando la respuesta con el mismo modelo). Solo bajo petición. La prioridad baja es parte del diseño de cola del VPS. El núcleo local usa el presupuesto de su perfil. [Modo de guion en el núcleo](contratos/CAMBIO-4.md).
- Salida con JSON Schema / gramática GBNF (llama.cpp) para el guion y la lista de momentos clave.

### 2.2 LLM de código: dos perfiles tras un mismo puerto (`CodeGenerator`)

| Perfil | Modelo | Licencia | Uso permitido |
|---|---|---|---|
| `local-nc` | **TwIL-8B** Q4_K_M balanced (4.98 GiB [V]; base IBM Granite 4.2 8B; razona con `<think>`) | **webAI Non-Commercial License 1.0** [V] | Solo pruebas y uso local del dueño. **Descartado por ahora**: ver la [evaluación local](16-evaluacion-twil-local.md) |
| `commercial` | **Qwen3-8B** (Apache 2.0 [C]) o **Seed-Coder-8B-Instruct** (MIT [V], contexto 32k, sin actualizaciones desde jun 2025 [V]) | Comercial | Producción |

**Estado (2026-11-18): TwIL-8B no es el candidato.** Para escenas se usa Qwen3-4B instruct en la Mac de 8 GB. TwIL se evaluó localmente en [16](16-evaluacion-twil-local.md): muestras pequeñas, memoria al límite (swap hasta ~5 GB, presión crítica en una condición), más lento entre 6 y 20 veces según la condición, y falló la validación con el prompt actual en 4 de 7 pruebas de la ronda 2. Se descarta en este hardware y por la licencia no comercial en producción; reevaluar con hardware más holgado. El perfil `commercial` (Qwen3-8B o Seed-Coder-8B) sigue sin medirse en un VPS.

**Nota de licencia de TwIL (importante).**
- Los pesos de TwIL-8B no son Apache aunque su base Granite lo sea; la licencia es no comercial [V, model card]. Los GGUF de terceros la heredan [V].
- Regla de diseño: el perfil se elige por configuración (`FERIMENTY_CODEGEN_PROFILE=local-nc|commercial`) y el binario **se niega a arrancar con `local-nc` si `FERIMENTY_ENV=production`**. Un test de CI comprueba esa guarda.
- No se sabe (no verificado) si la licencia cubre también las salidas generadas por el modelo. Hasta leer el texto completo o consultar a webAI, no publicar a terceros nada generado con TwIL-8B. Usarlo solo para comparar calidad en los benchmarks y para el uso personal del dueño.
- Otras limitaciones de TwIL-8B [V]: sin evaluación de HTML/CSS/JS ni de JSON estructurado; emite `<think>`. En el pipeline se usa con `enable_thinking=False` (modo no evaluado por el autor) o con presupuesto de razonamiento muy bajo, y se mide en el benchmark.

### 2.3 Tabla comparativa de LLM (CPU y Mac)

Fórmula: tok/s ≈ ancho de banda efectivo / GB leídos por token. Eficiencia típica 60-77 % del máximo [E; una referencia en M4 dio ~77 % [V]]. Un solo flujo.

| Modelo | Q4_K_M | RAM (modelo + 8k ctx) | Mac de desarrollo M1 16 GB, Metal [E] (solo referencia de desarrollo) | VPS 8-16 vCPU compartidos [E] | Licencia |
|---|---|---|---|---|---|
| Qwen3-4B-Instruct-2507 | ~2.5 GB | ~4 GB | 18-24 tok/s | 5-10 tok/s | Apache 2.0 [C] |
| Qwen3-4B-Thinking-2507 | ~2.5 GB | ~4 GB | igual, pero gasta 1-4k tokens razonando | igual | Apache 2.0 [C] |
| Qwen3-8B | ~5.0 GB | ~6.5 GB | 10-14 tok/s [E; un agregador dice 38 tok/s, supera el límite físico de 68 GB/s y lo descarto] | 3-5 tok/s | Apache 2.0 [C] |
| Seed-Coder-8B-Instruct | ~5.0 GB | ~6.5 GB | 10-14 tok/s | 3-5 tok/s | MIT [V] |
| TwIL-8B | 4.98 GiB [V] | ~7 GB | 10-13 tok/s sin thinking [E] (medido en una M1 de 8 GB: ver [16](16-evaluacion-twil-local.md); quedó muy por debajo) | 3-5 tok/s | **No comercial** [V] |

Datos verificados sobre velocidad real: no hay un benchmark fiable de Qwen3-8B en llama.cpp sobre M1 en las fuentes consultadas [V, ausencia]; un 4B en una iGPU Ryzen AI Max+ 395 da 45-86 tok/s [V] (no es CPU); un Xeon de 4 vCPU satura a ~3.6 tok/s con un 7B por ancho de banda [V]. Las cifras de la tabla son extrapolaciones [E] y el benchmark las sustituye.

**Palanca de coste nº 1: que el LLM escriba poco.** Una imagen de escena en HTML/CSS/SVG libre son ~900-1500 tokens. Con un sistema de plantillas del backend (layout, paletas, componentes SVG reutilizables por personaje) y el LLM rellenando solo un JSON/bloque SVG acotado, se baja a ~500-800 tokens [E]. Caché de prefijo (`--cache-reuse`) para el system prompt común (2k tokens de prefill que no se repiten).

### 2.4 TTS ligero con clonación (~30 s de muestra)

**Pocket TTS (Kyutai)** es el candidato principal. Datos [V, fuentes de terceros]: ~100M parámetros, corre en CPU, clonación zero-shot desde una muestra corta, español incluido en el repositorio oficial (EN, FR, DE, PT, IT, ES) y exports ONNX de la comunidad con paquetes de 6 y 24 capas. Rendimiento reportado: ~6x tiempo real con 2 núcleos en un MacBook Air M4 [V]; en x86 de servidor, 2-4x [E]. El usuario cita ~300 MB de peso: coherente con 100M parámetros en fp32/fp16 más codec [E].

- **Licencia: conflicto.** Código MIT; pesos CC BY 4.0 según un espejo, MIT según otros agregadores [V, en conflicto]. Además el espejo pide no usarlo para suplantación sin consentimiento [V]. Leer la ficha oficial `kyutai/pocket-tts` y guardar copia antes de producción. CC BY 4.0 exige atribución, que es viable.
- Muestra: pedir 20-30 s limpios; calcular el embedding de voz **una vez por usuario** y cachearlo.
- Alternativas tras el mismo puerto `SpeechSynthesizer`: Kokoro-82M (no clona, Apache 2.0 [V]) + OpenVoice v2 (MIT [C]) como conversor de timbre; Chatterbox / Qwen3-TTS 0.6B (mejor calidad, pensados para GPU [V]). Descartados por licencia: XTTS-v2 (CPML), F5-TTS (CC-BY-NC) [V].
- Consentimiento: guardar consentimiento explícito del dueño de la voz y marcar el audio como sintético. La normativa europea de transparencia puede aplicar [C]; consultar a un abogado.

### 2.5 Subtítulos

Como el texto ya se conoce, usar alineación forzada: puerto `SubtitleAligner` en cascada (1) wav2vec2 CTC por ONNX Runtime (`ort`/`wav2vec2-rs` [V]), (2) `whisper-rs` si falla, (3) reparto proporcional por caracteres. Normalizar cifras antes de alinear [V]. Evitar modelos MMS (CC-BY-NC [C]) y aeneas (AGPL [C]). Los subtítulos se queman con ffmpeg (`ass`/`subtitles`).

## 3. Presupuesto por etapa (video de referencia)

Video de referencia [E]: 60 s, **10 momentos clave**, 1080x1920 (vertical) o 1920x1080, guion ~150 palabras, ~700 tokens por escena con plantillas.

| Etapa | Recurso | Tiempo en Mac de desarrollo M1 16 GB (4B / 8B) [E] | Tiempo en VPS 16 vCPU compartidos (4B / 8B) [E] | RAM pico |
|---|---|---|---|---|
| 1. Guion (4B-instruct, ~800 tok) | LLM | ~45 s | ~90-130 s | ~4 GB |
| 2. Escenas (10 x 700 = 7k tok + 20 % reintentos = 8.4k) | LLM (dominante) | 4B: ~7 min; 8B: ~12 min | 4B: ~14-25 min; 8B: ~28-45 min | 4-7 GB |
| 3. Screenshot Chromium (10 escenas) | CPU | ~5-15 s | ~10-30 s | ~0.5-0.8 GB por Chromium |
| 4. TTS (Pocket) + embedding en primer uso | CPU | ~20-40 s | ~30-60 s | ~1.2 GB |
| 5. Alineación | CPU | ~5-15 s | ~10-20 s | ~0.5-1 GB |
| 6. Ensamblado ffmpeg (10 PNG + audio + ASS, libx264 `stillimage`) | CPU | ~10-25 s | ~20-45 s | ~0.5 GB |

Total en solitario: **~15-27 min (VPS, 4B)**; con 8B de código, 30-50 min (VPS) [E]. En la Mac de desarrollo: ~9-14 min (4B) y 14-20 min (8B), solo como referencia. Las etapas 4-5 (voz y alineación) son independientes de la 2-3 (escenas y capturas) y pueden ejecutarse en paralelo; solo la 6 (ensamblado) espera a ambas, así que el tiempo total se acerca a `guion + max(escenas, voz) + ensamblado`, y como el LLM de escenas domina, la voz queda prácticamente oculta detrás. El LLM de escenas es el 75-90 % del tiempo. Tokens por video ~9.2k (4B-guion + código) [E].

## 4. Capacidad (10 usuarios, cola asíncrona)

Rendimiento agregado con `--parallel 2-3` (la decodificación comparte la lectura de pesos; ~1.5-1.8x agregado) [E].

| Plataforma | tok/s agregados (4B) | Videos/hora (60 s) | Último de 10 simultáneos | Veredicto |
|---|---|---|---|---|
| VPS 4 vCPU / 8 GB | ~4-6 | ~1.5-2 | >5 h | Solo staging; no sirve para 10 usuarios |
| VPS 8 vCPU / 16 GB | ~7-10 | ~2.5-3.5 | ~3-4 h | Beta cerrada de 2-3 usuarios con el 4B |
| VPS 16 vCPU / 32 GB (CAX41/CX53) | ~12-18 | ~4-6 | ~2-2.5 h | Mínimo aceptable de producción con 4B y plantillas |

Con el LLM de código de 8B dividir los videos/hora por ~1.7 [E]. Escenario realista (10 usuarios activos, un video cada 30-60 min por persona, llegadas aleatorias): con un VPS de 16 vCPU la saturación es casi continua [E]; por eso la cola justa, la ETA honesta y las cuotas blandas (sección 7) son parte esencial del producto y el escalado vertical del VPS es la primera palanca.

Fórmula del "tiempo estimado" en el front: `espera = tokens_en_cola_delante / tok_s_agregados + tiempo_propio`, redondeada hacia arriba.

## 5. Contenedores y RAM por contenedor

Reparto lógico (Docker Compose, imágenes `linux/amd64` y `linux/arm64` con `buildx`):

| Contenedor | Contenido | RAM (límite recomendado) | CPU |
|---|---|---|---|
| `proxy` | Caddy o Traefik, TLS público (Let's Encrypt/ACME), mTLS hacia el interior, rate limit | 64-128 MB | 0.1 |
| `pki` | CA interna (intermedia, p. ej. `step-ca`), solo red interna; emite certificados de corta vida a cada servicio | 32-64 MB | 0.1 |
| `front` | Rust sirviendo estáticos (o ficheros servidos por el proxy) | 32-64 MB | 0.1 |
| `back` | API axum, planificador, cola, auth | 200-400 MB | 0.5-1 |
| `mongo` | MongoDB, `wiredTigerCacheSizeGB: 0.75-1` | 1-2 GB | 1 |
| `ai-orchestrator` | Worker Rust del módulo IA (claim de jobs, pipeline, validación) | 150-300 MB | 0.5 |
| `llm` | `llama-server` (guion y código; un modelo residente) | 4B: 4-6 GB (2.5 + KV 2 slots ~2.4 GB); 8B: 8-9 GB | todos los hilos libres |
| `tts` | Pocket TTS (ONNX o Candle) + alineador | 1.2-2 GB | 2-4 hilos |
| `render` | Chromium headless (1-2 instancias) + ffmpeg | 1.5-2.5 GB | 2 |
| SO + Docker + caché de página | | 2-4 GB | |

El cifrado mTLS entre contenedores añade un coste de CPU/RAM despreciable (decenas de MB en total) frente al LLM; el único servicio que no habla TLS por sí mismo (`llama-server` no valida certificados de cliente) lleva un sidecar TLS delante, ya contado en el margen del SO. Totales [E]: **~14 GB con 4B** (cabe justo en 16 GB sin holgura), **~18-20 GB con 8B de código** (ideal 32 GB). KV de Qwen3-4B ~147 KB/token en fp16 (8k de contexto ~1.2 GB por slot) [E].

Reglas: `mem_limit` por contenedor y `oom_score_adj` bajo para Mongo; un solo modelo LLM residente (`--parallel 2-3`), `--mlock` en pesos, `keep_alive` 10 min; zram + 4 GB de swap solo como red de seguridad. Chromium en contenedor sin red de salida, usuario sin privilegios, CSP estricta, `--disable-gpu`, sin acceso al host: el HTML lo escribe un LLM y es código no confiable. Disco: modelos 10-15 GB, imágenes Docker 6-10 GB, trabajo temporal ~50-150 MB por video (PNG + wav; mucho menos que antes), MP4 final 10-30 MB; con TTL de 14-30 días bastan 80-160 GB.

## 6. Niveles de VPS (sin dedicado)

Precios sin IVA, aproximados, para pedidos nuevos en noviembre de 2026. Hetzner subió precios en abril y 15 de junio de 2026 [V, oficial]: verificar siempre en la web.

| Nivel | Ejemplos | vCPU / RAM / disco | Precio/mes | Para qué sirve |
|---|---|---|---|---|
| S (solo plataforma) | Hetzner CX/CAX pequeños, Contabo Cloud VPS 10/20 | 2-4 vCPU / 4-8 GB / 80-100 GB | ~5-9 EUR [V, aggregators: Contabo desde ~4.4-6 EUR, subió en 2026] | `proxy`, `front`, `back`, `mongo`, cola. **Sin IA**. Solo sirve como staging o beta mínima |
| M (IA mínima) | Netcup RS 2000 G12 (8 vCPU AMD EPYC / 16 GB) | 8 / 16 GB / ~256 GB | ~17.5 EUR [V, un listado sin fecha]; la G12.5 ~34-39 EUR [V] | Plataforma + 4B; 2-3 usuarios |
| L (IA con 4B) | **Hetzner CAX31** (ARM Ampere, 8 vCPU / 16 GB / 160 GB) | 8 / 16 / 160 | **20.99 EUR** [V, oficial; 21.49 con IPv4 [V]] | Igual que M; ARM da mejor precio, pero hay -17 % en un hilo [V] y no hay benchmark de LLM (ver 08) |
| XL (IA con 4B/8B) | **Hetzner CAX41** (ARM, 16 vCPU / 32 GB / 320 GB) o **CX53** (x86, 16 vCPU / 32 GB) | 16 / 32 | **CAX41 40.99 EUR** [V]; **CX53 29.49 EUR** [V] | Mínimo para IA seria en CPU. Aviso: un blog reporta botón "Crear" desactivado en planes CX/CAX durante el otoño de 2026 [V, no confirmado]: comprobar disponibilidad |
| XL alternativo | Contabo Cloud VPS 40 (12 vCPU / 48 GB / 250 GB), OVH VPS-4 (24 GB) | 12 / 48 | ~25 EUR (Contabo) [V, doc anterior]; ~23 USD (OVH) [V, en conflicto] | Mucha RAM barata; CPU compartida y rendimiento variable: medir antes de comprometer |
| Fuera de alcance | Hetzner CCX/CPX dedicados (CPX41 triplicó precio, hasta ~120 EUR en USA [V]) | | | Demasiado caros para el objetivo |

Recomendación por nivel: **L/XL con 4B** en un solo VPS (~21-41 EUR/mes, es la decisión vigente), asumiendo ~3-6 videos/hora [E] y avisando de ello al usuario; nunca con 8B de código a escala de 10 usuarios. ARM Ampere sirve (llama.cpp tiene kernels NEON), pero el ancho de banda de memoria por VM es el factor decisivo y no hay medición pública de Qwen3-4B en CAX [V, ausencia]. Comparar CAX31 con una x86 equivalente con `llama-bench` en la hora gratuita de prueba (se cobra por horas).

## 7. Política "sin límite" sostenible

"Sin límite" se implementa como **cuotas blandas con cola justa**: nadie recibe un 403 por generar mucho, pero el uso intensivo pasa a segundo plano.

| Mecanismo | Valor inicial [E] | Efecto |
|---|---|---|
| Cuota blanda por ventana móvil de 24 h | ~20 min de video generado | Al superarla, los trabajos del usuario pasan a prioridad `baja`; siguen ejecutándose |
| Cuota dura anti-abuso | ~200 min/día o 60 videos/día | 429 con mensaje claro; revisión manual |
| Duración máxima por video | 3 min (configurable 60 s en `fast`) | Acota tokens: el coste crece linealmente con escenas |
| Escenas máximas por video | 30 | Acota el trabajo del LLM |
| Concurrencia por usuario | 1 activo + 2 en cola | Evita que uno acapare |
| Cola justa | Round-robin ponderado por usuario, con envejecimiento (aging) para evitar inanición | Estimación de espera honesta |
| Prioridades | Tabla única P0-P4 de la sección 7.1 | Etapas ya iniciadas pasan delante de nuevas (SRPT aproximado) |
| Tope de reintentos | 2 por escena; escena de respaldo por plantilla | Acota tokens |
| Modo thinking | Solo a petición, P3, tope de razonamiento | Evita gasto oculto |
| Admisión global | Máximo de videos en vuelo por RAM libre; ETA > umbral: diferir | La cola crece, el servidor no muere |
| Retención | MP4 14-30 días, intermedios borrados al terminar | Disco acotado |
| Registro | Correo verificado, rate limit en el proxy, bloqueo por abuso | Barrera contra bots mientras es gratis |
| Términos | "Uso razonable", derecho a reducir prioridad, aviso de cambio de política | Permite introducir límites sin romper la promesa |

### 7.1 Prioridades de la cola (tabla única; la misma en 04 §4.4)

Cuanto menor el número, antes se atiende. La prioridad decide el **orden de despacho** entre trabajos que esperan; la cola justa por usuario (`vt`) desempata dentro de un mismo nivel.

| Nivel | Nombre | Qué trabajos entran | Qué significa, en palabras simples |
|---|---|---|---|
| **P0** | Inmediato | Guion rápido (modo instruct) | Lo más urgente: la persona acaba de pulsar "crear" y está mirando la pantalla; la primera respuesta debe llegar enseguida. |
| **P1** | Alguien está esperando | **Regeneración manual de una escena** (`reroll`, `corregir`, `plantilla`, `texto`) y etapas cortas (TTS por bloque, alineación, ffmpeg de un clip o del ensamblado) | Hay una persona esperando justo ese resultado, o es un trabajo corto que acaba algo ya empezado. Es poco trabajo y se despacha pronto. |
| **P2** | Normal | Escenas en modo rápido del video encargado | El trabajo corriente de producir un video; avanza por orden de llegada con reparto justo entre usuarios. |
| **P3** | Calidad (opcional) | Modo thinking / calidad | Más lento y solo a petición; no debe hacer esperar a quien usa el modo rápido. |
| **P4** | Segundo plano | "Regenerar todo", lotes, y los trabajos de quien superó su cuota blanda | Lo menos urgente: se hace con lo que sobre. Nadie lo está mirando segundo a segundo. |

**Por qué regenerar una escena va antes que "regenerar todo".** Regenerar una escena es un trabajo corto (un minuto o dos de LLM) y hay una persona delante de la pantalla esperando verlo; si tuviera que hacer cola detrás de un "regenerar todo" (decenas de escenas, muchos minutos) el editor parecería roto. Atender primero lo corto cuando alguien espera reduce la espera media sin retrasar de forma apreciable lo largo. A cambio, para que no se use para colarse: tope de regeneraciones interactivas pendientes por usuario (3), cuentan en la cuota blanda, y al excederla pasan a P4.

**Reglas adicionales.** Las etapas de un proyecto ya iniciado reciben un pequeño bonus para no dejar videos a medias (aproximación a SRPT). El *aging* sube un nivel a quien lleva más de 10 minutos esperando, **hasta P1 como mínimo** (nunca P0), para evitar la inanición de P3/P4. La cuota blanda degrada uno o dos niveles (nunca rechaza).

Contabilidad interna en **créditos de cómputo** (tokens generados + segundos de audio), invisibles al usuario hasta que se necesiten; esto deja preparado el paso a planes de pago sin rediseñar.

## 8. Un solo VPS: topología y contrato del worker

Decisión del dueño: **todo corre en un solo VPS por ahora**. No hay infraestructura de producción fuera del VPS. Los workers de IA son **contenedores del mismo VPS** (modelo `llm`, TTS, render). La Mac del dueño solo se usa para desarrollo y pruebas (perfil `dev-mac`, ver 8.4), nunca para producción.

### 8.1 Consecuencia de capacidad

- El nivel mínimo para producción con IA es L/XL con el 4B (sección 6): ~3-6 videos/hora [E]. Con 10 usuarios activos la cola se satura con frecuencia; se compensa con cola justa, ETA honesta y cuotas blandas (sección 7), no con más equipos.
- Si la demanda supera al VPS: primero escalar el VPS (CAX41/CX53 o mayor) y medir con `08`; solo después, y como decisión futura, mover workers a otro host aprovechando el contrato de 8.2.
- No se asume GPU ni ningún acelerador: todo el diseño y todas las estimaciones de este documento son de CPU en VPS.

### 8.2 Contrato del worker (pull con leases)

El worker habla con el `back` por un **puerto/contrato estable**; hoy corre en el mismo host y mañana podría correr en otro sin cambiar código.

- El worker (Rust, `ai-orchestrator`) abre conexiones **salientes** hacia el `back`: `POST /internal/v1/jobs/claim` (long-poll, con `capabilities` y `lease`), `POST /internal/v1/jobs/{id}/heartbeat`, `POST /internal/v1/jobs/{id}/complete` con artefactos (PNG/HTML/audio) o el error.
- **Todo el canal va por TLS con mTLS obligatorio** (certificado de cliente emitido por la CA interna, doc 04 §1.2 y doc 06 TLS-xx), además del token de worker rotable y la firma de resultados. El `back` valida el esquema de salida antes de aceptarlo.
- Leases con caducidad: si un worker muere o se reinicia, el job vuelve a la cola. Reintentos idempotentes por etapa.
- Los workers anuncian capacidades (`llm-4b`, `llm-8b-commercial`, `llm-twil-nc` solo para el dueño, `tts`, `render`) y el planificador asigna según prioridad y capacidad.
- La arquitectura hexagonal lo permite: los puertos `ScriptWriter`, `CodeGenerator`, `SpeechSynthesizer`, `SubtitleAligner` tienen adaptadores locales (llama-server por HTTPS dentro de la red Docker) y un worker en otro host sería solo otro lugar donde corre el mismo módulo IA.

### 8.3 Topología

```mermaid
flowchart LR
    U[Usuario] -->|"HTTPS publico, ACME"| RP

    subgraph VPS[Un solo VPS, Docker]
        RP[proxy Caddy<br/>TLS publico ACME] -->|mTLS| FE[front estatico]
        RP -->|mTLS| BE[back Rust API + planificador]
        BE <-->|TLS| DB[(MongoDB)]
        BE <--> Q[[cola de jobs con leases]]
        BE --> ST[(Almacenamiento MP4 / PNG)]
        ST --> RP
        PKI[pki CA interna]:::pki

        subgraph WK[Workers de IA - contenedores]
            WL[worker llm]
            WM[worker media<br/>TTS, alineacion, Chromium, ffmpeg<br/>sin red de salida]
            LLM[llama-server<br/>modelo residente]
            WL -->|mTLS| LLM
        end

        WL -->|mTLS saliente claim/heartbeat/complete| BE
        WM -->|mTLS saliente| BE
    end

    BE -->|HTTPS| MAIL[API de correo externa]
    classDef pki fill:#eee,stroke:#555
```

Por qué esta topología:

1. **Simplicidad operativa:** un solo host, un solo `compose`, una sola copia de seguridad y un solo punto que asegurar.
2. **Seguridad:** el HTML generado se renderiza en un contenedor sin red; el único puerto publicado es el del proxy; todo enlace interno usa mTLS (doc 06).
3. **Escalabilidad prevista, no implementada:** gracias al contrato de 8.2, un worker adicional en otro host solo necesitaría un certificado de la CA interna y alcance al `back`.

### 8.4 Desarrollo en la Mac del dueño (perfil `dev-mac`)

- La Mac solo sirve para desarrollar, probar y ejecutar `08-plan-de-benchmarks.md`. No es parte de producción.
- Hecho clave para desarrollo: Docker en macOS ejecuta los contenedores en una VM Linux sin Metal [V]; el `container` de Apple (macOS 26+) tampoco expone GPU [V]. Por eso, en `dev-mac`, `llama-server` (o MLX) se ejecuta nativo y los demás contenedores le hablan por HTTPS local (misma CA de desarrollo). Docker Model Runner (`vllm-metal`) sigue un esquema parecido [V].
- Las cifras "Mac de desarrollo" de las tablas 2.3 y 3 son solo referencia para quien desarrolla.

### 8.5 Fases

1. Desarrollo y benchmarks en la Mac de desarrollo.
2. VPS de prueba por horas (CAX31/CAX41/CX53) para sustituir los [E] por [V] (doc 08).
3. Producción en un solo VPS L/XL.
4. Si crece: VPS mayor o un segundo host con el mismo contrato de worker.

## 9. Riesgos

| # | Riesgo | Prob. / Impacto | Mitigación |
|---|---|---|---|
| 1 | LLM de código demasiado lento en CPU | Alta / Alto | Plantillas, caché de prefijo, 4B por defecto, escalado vertical del VPS, ETA, tope de admisión |
| 2 | HTML/SVG inválido o ilegible | Alta / Medio | Esquema de escena, validación DOM, 2 reintentos, escena de respaldo por plantilla |
| 3 | HTML malicioso o con red (Chromium ejecuta JS) | Media / Alto | Prohibir `<script>` y recursos externos en el validador, CSP, contenedor sin red, usuario sin privilegios, límites de CPU/RAM/tiempo |
| 4 | OOM por LLM + Chromium + Mongo | Media / Alto | `mem_limit`, `oom_score_adj`, 1-2 Chromium, zram |
| 5 | Uso de TwIL-8B en producción | Media / Alto | Perfil `local-nc` bloqueado en producción; test en CI; benchmarks solo internos |
| 6 | Licencia de pesos de Pocket TTS (CC BY 4.0 vs MIT) | Media / Medio | Leer ficha oficial, guardar licencia, atribución, puerto reemplazable |
| 7 | Mal uso de voz clonada | Media / Alto | Consentimiento verificable, auditoría, marca sintética, bloqueo de voces de famosos |
| 8 | Worker o contenedor de IA que se reinicia o muere (OOM, fallo) | Media / Medio | Leases, reintentos idempotentes, `restart: unless-stopped`, límites de memoria |
| 9 | Precios y disponibilidad de VPS (Hetzner subió dos veces en 2026; CX/CAX posiblemente sin stock) [V] | Media / Medio | Docker portable, proveedor intercambiable, contrato mensual |
| 10 | Abuso del servicio gratuito sin límite | Alta / Medio | Política de la sección 7, correo verificado, rate limit |
| 11 | Un único VPS es punto único de fallo | Media / Alto | Copias de seguridad cifradas fuera del VPS, restauración probada (doc 06 DAT-02), `restart` automático; HA queda diferida |
| 12 | Modelos nuevos más baratos/mejores | Alta / Bajo | Puertos hexagonales y banco de pruebas propio (08) |

Pendiente de evaluar: el sistema propio de memoria para LLM del usuario (cuando lo comparta) vs la estrategia de un modelo residente de la sección 5; puede cambiar el presupuesto de RAM y `--parallel`.

## 10. Validación

Antes de contratar a largo plazo, ejecutar `08-plan-de-benchmarks.md` en la Mac de desarrollo y en 1-2 VPS de prueba (CAX31/CAX41, CX53; se cobra por horas), y reemplazar cada [E] de este documento por un [V] propio.

## 11. Fuentes consultadas

Todas son de terceros salvo las fichas de modelos y la tabla oficial de Hetzner.

- Hetzner: [ajuste de precios oficial](https://docs.hetzner.com/general/infrastructure-and-availability/price-adjustment/), [subida de junio 2026](https://privatedevops.com/news/hetzner-june-2026-cloud-price-increase-what-to-do), [disponibilidad y precios](https://www.bitdoze.com/hetzner-cloud-cost-optimized-plans/), [CPX41 triplicado](https://heise.de/-11333037), [CAX vs CPX](https://lowendbox.com/blog/hetzner-cax-vs-cpx-whats-the-deal-with-arm), [ARM vs x86](https://www.bitdoze.com/arm-vs-x86-vps-server-benchmarks/)
- Netcup: [RS 2000 G12](https://www.vpsbenchmarks.com/hosters/netcup/plans/rs-2000-g12), [reseña 2026](https://valebyte.com/en/blog/netcup-review-2026-the-price-performance-king-and-its-fine-print/). Contabo: [cambios de precio 2026](https://pricingsaas.com/companies/contabo), [precios](https://onedollarvps-com.pages.dev/pricing/contabo-pricing). OVH: [VPS-4](https://www.vpsbenchmarks.com/hosters/ovhcloud/plans/vps-4)
- Docker y Metal: [Docker Model Runner vllm-metal](https://www.docker.com/blog/docker-model-runner-vllm-metal-macos/), [Apple container](https://betterstack.com/community/guides/linux/apple-container-machines/), [docker_mlx_cpp](https://github.com/ml-explore/mlx/discussions/3349), [Red Hat/Podman](https://developers.redhat.com/articles/2025/06/05/how-we-improved-ai-inference-macos-podman-containers)
- TwIL-8B: [model card](https://huggingface.co/webAI-Official/TwIL-8B). Seed-Coder: [ficha](https://huggingface.co/ByteDance-Seed/Seed-Coder-8B-Instruct)
- TTS: [Pocket TTS GitHub](https://github.com/kyutai-labs/pocket-tts), [Pocket TTS HF](https://huggingface.co/kyutai/pocket-tts), [Pocket TTS ONNX](https://huggingface.co/miraclemind/pocket-tts-onnx), [espejo OpenVoiceOS (licencia)](https://huggingface.co/OpenVoiceOS/phoonnx-pocket-tts), [BenchLM](https://benchlm.ai/models/kyutai-pocket-tts)
- Alineación: [wav2vec2-rs](https://crates.io/crates/wav2vec2-rs/0.0.1), [forced-alignment-rs](https://github.com/ultrasaurus/forced-alignment-rs)
