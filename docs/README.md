# Ferimenty — Documentación base

Ferimenty genera videos de historias con IA local. El núcleo implementado usa Rust hexagonal, SQLite y un front HTML/CSS/JS. El contrato del futuro servicio de cuentas y pagos describe MongoDB y un proxy con TLS.

Para retomar el trabajo, consulta el [registro de continuidad](continuidad.md), los [destinos de distribución](distribucion.md) y la [guía MCP](../deploy/mcp/README.md). El [manual de video](video-exportaciones.md) describe los cuatro formatos, el lienzo nativo y las variantes con subtítulos.

## Estado de la documentación

| # | Documento | Estado |
|---|---|---|
| 01 | [Análisis de StoryForge](01-analisis-storyforge.md) | Hecho (fase 1) |
| 02 | [Playbook de escenas PNG por código](02-playbook-escenas-png.md) | Hecho (fase 1, alcance actualizado) |
| 03 | [VPS, modelos y capacidad](03-vps-modelos-y-capacidad.md) | Hecho (fase 1) |
| 04 | [Arquitectura hexagonal y despliegue Docker](04-arquitectura.md) | Hecho (fase 2) |
| 05 | [Modelo de datos MongoDB](05-modelo-datos-mongodb.md) | Hecho (fase 2) |
| 06 | [Plan de seguridad](06-plan-de-seguridad.md) | Hecho (fase 2) |
| 07 | [Plan del front y marca](07-plan-front-y-marca.md) | Hecho (fase 2) |
| 08 | [Plan de benchmarks](08-plan-de-benchmarks.md) | Hecho (fase 1) |
| 09 | [Legal: menores y términos](09-legal-menores-y-terminos.md) + [borradores](legal/) | Borrador; revisar con abogado |
| 10 | [Almacenamiento, costos y proveedores](10-almacenamiento-costos-y-proveedores.md) | Hecho; confirmar precios |
| 11 | [Modo local y MCP](11-modo-local-y-mcp.md) · [Guía de uso MCP](../deploy/mcp/README.md) | Diseño (fase 3); el modo local y el MCP de 24 herramientas ya están implementados en el núcleo (14) |
| 12 | [Voces incluidas gratis](12-voces-incluidas.md) | Hecho; actualizado con Qwen3-TTS (v14); pendiente prueba auditiva |
| - | [Voz de calidad con Qwen3-TTS](contratos/VOZ-QWEN-TTS.md) · [CAMBIO-14](contratos/CAMBIO-14.md) · [Réplica de voz](voz-clonacion-diseno.md) | Implementado y medido en macOS arm64 (contrato v14); sin probar en Windows/Linux; calidad auditiva sin verificar |
| 13 | [Procedimientos: menores y denuncias de voz](13-procedimientos-menores-y-denuncias.md) | Hecho y aplicado a 04/05/06/09/10 |
| 14 | [Plan de construcción del núcleo](14-plan-construccion-nucleo.md) | N0–N10 verificados con el alcance indicado en el propio documento (autoría real por MCP y Claude Desktop sin verificar). Contrato Rust v8. |
| 15 | [Verificación de medios reales](15-verificacion-medios.md) | N9, corrida CLI N10 y ensamblado por MCP verificados. |
| 16 | [Evaluación local de TwIL-8B](16-evaluacion-twil-local.md) | Medido en la Mac de 8 GiB frente a Qwen3-4B (muestras pequeñas; solo uso personal, licencia no comercial). Descartado por ahora. |
| 21 | [Pagos para LATAM y EE. UU., base fiscal y firma de código](21-pagos-latam-usa-y-fiscal.md) | Comparativa y preguntas para el contador. Stripe México es el carril principal y PayPal Subscriptions el segundo según DD-16. Los micropagos son un ahorro sujeto a aprobación de la cuenta. Costos y netos son estimaciones. Los escenarios con firma son referencia histórica tras DD-14. |
| 19 | [Antiingeniería inversa y blindaje del MCP](19-antiingenieria-inversa-y-mcp.md) | Diseño de licencias, MCP y protección del cliente. DD-10 fija una máscara RE-17 de retención corta. DD-14 fija distribución sin firma oficial, con canal oficial, SHA-256 y minisign del proyecto. El crate de formatos y la integración de Cloud tienen avances distintos. |
| - | [Escenas en dos etapas (contrato v7)](contratos/ESCENAS-DOS-ETAPAS.md) · [CAMBIO-7](contratos/CAMBIO-7.md) | Implementado y predeterminado de proyectos nuevos. Medido con Qwen3-4B (n = 6, ronda 4) con salvedades: ajustado sobre la misma muestra y sin mejora visual clara (ver [continuidad](continuidad.md#salvedades-verificadas-de-la-ronda-4-resumen-benchtwilronda4resumenmd-y-revisión-visual-del-orquestador)). |
| - | [Diseño: esfuerzo del guion y memoria enriquecida](contratos/GUION-ESFUERZO.md) · [prompts](contratos/prompts-guion/README.md) | Implementado (contrato v8, [CAMBIO-8](contratos/CAMBIO-8.md)) y medido con Qwen3-4B ([ronda 5](../bench/twil/ronda5/resumen.md), n = 4 por esfuerzo, alto n = 1). El crítico 4B puntúa casi siempre 10: no se demuestra que medio o alto mejoren la historia. |
| - | [Edición y rehecho parcial por escena (contrato v9)](contratos/CAMBIO-9.md) | Implementado (rama `feat/editor-escenas`): prompt, narración, voz, rehacer y volver a una versión por escena, con reensamblado parcial. Probado con fakes; sin medición con el modelo real. |
| 18 | [Plan de suscripción, referidos y protección](18-plan-suscripcion-referidos-y-proteccion.md) | Diseño y decisiones DD-1 a DD-16. Cuenta y cobro por la web, Premium local sin cuota, créditos de cómputo en la Fase W y distribución sin firma oficial. DD-16 fija `ferimenty.com` y añade PayPal Subscriptions como segundo método. La sección inicial conserva las preguntas del dueño. |
| 20 | [Revisión Codex del plan de suscripción](20-revision-codex-plan-suscripcion.md) | Revisión X5 del 20 de noviembre y seguimiento del 21. Hallazgos, decisiones posteriores y evidencia de C1 y de las tareas X1–X6. |
| 22 | [Política de reembolsos y baja por piratería: análisis](22-politica-reembolsos-y-piratería-análisis.md) | Análisis y recomendación (2026-11-20): garantía de 7 días sin penalización, sin reembolso por insatisfacción después, tabla por jurisdicción con lo verificado, textos de casillas ES/EN. Cambios aplicados a 18, 19, 05 y los borradores legales; aprobada por el dueño como propuesta (DD-11, Q25 cerrada), pendiente de revisión legal. No es asesoría legal; revisar con abogado. |
| 23 | [Hosting barato y gratis](23-hosting-barato-y-gratis.md) | Comparativa del 20 de noviembre con arquitectura y costos estimados. Sirve para evaluar la Fase A. El DNS, el servicio Cloud y su restauración tienen verificaciones propias pendientes. |
| — | [Guía de instalación sin firma (macOS y Windows)](guia-instalacion-sin-firma.md) | Guía para el usuario final (2026-11-20, DD-14): canal oficial, SHA-256 y minisign, Gatekeeper y SmartScreen, problemas, desinstalación. macOS verificado con fuentes de Apple; Windows **pendiente de probar**; clave pública y dominio por publicar |
| - | [Borrador: política de reembolsos, cancelación y bajas](legal/politica-de-reembolsos-y-bajas.md) | Propuesta aprobada por DD-11. Revisión con abogado y datos del titular pendientes. Los borradores requieren alinear el tratamiento de PayPal con DD-16 antes de publicarlos. |
| - | [Contrato Cloud C1](contratos/CLOUD-C1.md) | Cloud Contract v1 congelado como base provisional de desarrollo. [OpenAPI](contratos/cloud-api.openapi.yaml), [esquemas Mongo](contratos/cloud-mongo-schemas/), [máquinas de estado](contratos/cloud-state-machines.md), [formatos Rust](contratos/LICENCIAS-FORMATOS.md), [pruebas de aceptación](contratos/CLOUD-PRUEBAS-ACEPTACION.md) y [pendientes](contratos/CLOUD-C1-PENDIENTES.md). Las decisiones PD siguen en el [traspaso](contratos/HANDOFF-CODEX-CLOUD.md). [IOP-1](../services/cloud/README.md) pasó localmente con un verificador Node independiente del servicio Rust. |
| - | [X3 Mongo local](../deploy/cloud/README.md) | Réplica de un miembro con commit, abort y copia/restauración sintética verificados localmente. El adaptador Mongo pasa la conformidad de `DocStore` contra ella y el servidor `ferimenty-cloud` (solo desarrollo) responde `/readyz`. Pendiente la aceptación del servicio Cloud según C1. |
| - | [Cobro con Stripe (modo test)](continuidad.md#x2--cobro-de-suscripciones-con-stripe-en-modo-test-2026-11-23) | Adaptadores Stripe y Mongo, casos de uso de Checkout, portal, cancelación y aplicación convergente de webhooks, con pruebas sin red y un E2E opcional (`FERIMENTY_IT_STRIPE=1`). Faltan el trabajador completo, reembolsos y disputas, PayPal, la raíz de producción y los textos legales. |
| - | [Fidelidad de las escenas a la narración](contratos/ESCENAS-FIDELIDAD.md) | Diseño (2026-11-23) y estado de implementación (2026-11-24): F0 a F3 hechas, F4 a F7 parciales, medición con Qwen real (cobertura 42 % a 63 % sin subir el tiempo). Contrato [v10](contratos/CAMBIO-10.md): `visual_action`, atuendos, poses de acción, fondos, props, cámara por plano. |
| - | [Contrato v10: fidelidad de las escenas](contratos/CAMBIO-10.md) | Implementado (rama `feat/fidelidad-escenas`, sin integrar en `main`). |
| - | [Contrato v12: composición de las escenas](contratos/CAMBIO-12.md) | Implementado (rama `feat/fidelidad-composicion`, sin integrar en `main`): planos general, medio y primer plano con el héroe ≥ 40 % del alto, cuerpo entero, expresiones con ojos abiertos, plantillas `flow-steps`, `data-figures`, `compare-split` y `trio-group`, hasta 3 personajes, fondo solo si el lugar es del reparto, respaldo ilustrado, parámetros de micro-movimiento en la spec. Medición en [ESCENAS-FIDELIDAD](contratos/ESCENAS-FIDELIDAD.md#estado-v12-composición). |
| - | [Contrato v13: biblioteca de símbolos y cobertura](contratos/CAMBIO-13.md) | Implementado (rama `feat/fidelidad-iconos-cobertura`): 821 iconos Tabler (MIT) saneados y estilizados, recuperación léxica con embeddings guardados (apagados por falta de mejora), reintento puntual por cobertura con composición determinista, variedad de plano, held-out de 12 narraciones. Cobertura held-out 29 % a 61 %; ver [ESCENAS-FIDELIDAD](contratos/ESCENAS-FIDELIDAD.md#estado-v13-biblioteca-de-símbolos-y-cobertura). Avisos de terceros: [THIRD-PARTY-NOTICES](../THIRD-PARTY-NOTICES.md). |
| - | [Modo «LLM anfitrión» por MCP](contratos/MCP-LLM-ANFITRION.md) | Diseño (2026-11-23): un LLM externo (Claude Code, Codex…) ejecuta cada rol por una cola de tareas (`next_task`, `submit_task_result`, `release_task`) sobre el puerto `LlmBackend`; sampling como complemento opcional; seguridad, pruebas con cliente simulado y plan de 9 rebanadas. Sin implementar ni probado con clientes reales. |
| - | [Réplica de voz: diseño pendiente](voz-clonacion-diseno.md) | Diseño corto: motor requerido, contrato del sidecar y flujo con consentimiento. Sin motor ni endpoint de subida; el selector muestra «Próximamente». |
| - | [Motor de render animado (contrato v11)](contratos/CAMBIO-11.md) · [evaluación](contratos/RENDER-ANIMADO-EVALUACION.md) | Implementado como alternativa seleccionable al crear el proyecto (`static_png` predeterminado, `animated_html`). Veredicto B: motor propio sobre el adaptador Chromium; HyperFrames solo como referencia. Medido en la Mac de 8 GB: cerca del doble de tiempo de render y la misma memoria pico. Windows nativo sin probar. |
| - | [Seguridad de entradas del flujo local (ENT-1 a ENT-3)](contratos/SEGURIDAD-ENTRADAS.md) | Implementado y probado en la rama `feat/seguridad-entradas`: validación central con límites por campo, CSP por hash en el HTML de escena, Chromium sin lectura de archivos y pruebas con cargas hostiles por destino (`scripts/check-security.sh`). Diferidos con disparador: prompt injection en el modo LLM anfitrión y subida de muestras de voz. |
| - | [Registro de continuidad](continuidad.md) | Vivo: cambios con hashes, estado verificado, backlog de mejoras. |
| - | [Destinos de distribución](distribucion.md) | Vivo: web en Docker/VPS y bundle Mac. |

## Pipeline y máquinas de estado tal como están hoy en el código

Leído de `crates/ferimenty-domain/src/logic/state.rs` (`allowed_transitions`, `required_state_for`, `reopen_target`), `crates/ferimenty-domain/src/model/job.rs`, `crates/ferimenty-app/src/stages/` y `crates/ferimenty-app/src/core.rs` (2026-11-23). Los diagramas se renderizaron con `@mermaid-js/mermaid-cli` (ver el registro de continuidad). Las etapas `voice` y `assemble` no usan LLM; el guion, la memoria, la segmentación y las escenas usan el rol indicado de `LlmRole`.

### Pipeline completo

```mermaid
flowchart TD
    IN["Proyecto: prompt inicial, duración, tonos, estilo, nodos_objetivo"] --> SC
    subgraph SC["Etapa script (gate llm)"]
        W["ScriptWriter escribe"] --> CK{"check_script: longitud, protagonista, gancho"}
        CK -->|"errores y quedan rondas"| W
        CK -->|"ok"| CR["Critic puntúa con rúbrica"]
        CR -->|"score bajo, rondas y tiempo disponibles"| W
        CR --> ME["MemoryExtractor sobre la mejor versión"]
    end
    SC --> GG(["GUION_GENERADO"])
    GG -->|"approve_script del usuario, o run_all si el crítico aprueba o force_approve"| GA(["GUION_APROBADO"])
    GA --> SG["Etapa segment: Segmenter (respaldo RuleSegmenter)"]
    SG --> SE(["SEGMENTADO"])
    SE --> VO["Etapa voice: TTS y alineado por beat"]
    VO --> AL(["AUDIO_LISTO"])
    AL --> ES
    subgraph ES["Etapa scenes"]
        BR["compose: SceneBrief por beat"] --> MD{"scene_authoring"}
        MD -->|"two_stage"| DI["SceneDirector, validate_direction"]
        DI --> AU["SceneAuthor, validate_spec y autofix, coherencia"]
        MD -->|"single"| AS["SceneAuthor devuelve direction y spec"]
        AU --> FX{"válida?"}
        AS --> FX
        FX -->|"no, quedan intentos"| CF["SceneFixer"]
        CF --> FX
        FX -->|"agotados"| FB["fallback_spec"]
        FX -->|"sí"| CP["Captura PNG con Chromium (gate chromium)"]
        FB --> CP
        CP -->|"captura rechaza la spec"| BR
    end
    ES --> IL(["IMAGENES_LISTAS"])
    IL --> AS2["Etapa assemble: ffmpeg, zoompan, transiciones, subtítulos, concat"]
    AS2 --> EN(["ENSAMBLADO"])
    EN -->|"edición de escenas o narración"| ED(["EDITADO"])
    ED --> AS2
```

### Estado del proyecto (`PipelineState`)

Las flechas son la tabla `allowed_transitions`. `reopen_from(etapa)` también retrocede varios pasos (por ejemplo de ENSAMBLADO a SEGMENTADO) y marca como obsoleto, sin borrar, lo que dependía de esa etapa.

```mermaid
stateDiagram-v2
    [*] --> BORRADOR
    BORRADOR --> GUION_GENERADO: script
    GUION_GENERADO --> GUION_GENERADO: nueva versión
    GUION_GENERADO --> GUION_APROBADO: approve_script
    GUION_APROBADO --> SEGMENTADO: segment
    GUION_APROBADO --> GUION_GENERADO: reabrir script
    SEGMENTADO --> AUDIO_LISTO: voice
    SEGMENTADO --> GUION_APROBADO: reabrir segment
    AUDIO_LISTO --> IMAGENES_LISTAS: scenes
    AUDIO_LISTO --> SEGMENTADO: reabrir voice
    IMAGENES_LISTAS --> ENSAMBLADO: assemble
    IMAGENES_LISTAS --> AUDIO_LISTO: reabrir scenes
    ENSAMBLADO --> ENSAMBLADO: reensamblar
    ENSAMBLADO --> EDITADO: ediciones
    EDITADO --> EDITADO: más ediciones
    EDITADO --> ENSAMBLADO: reensamblar
```

### Trabajos (`JobStatus`)

Un proyecto admite un solo trabajo activo (si no, `StageRunning`). `run_all` es un trabajo con `stage = None` que encadena etapas según el estado y se detiene en GUION_GENERADO si nadie aprueba el guion. Al arrancar, los trabajos `queued` o `running` pasan a `interrupted`; el estado del proyecto solo avanza al terminar una etapa, así que relanzar continúa con lo ya guardado por beat.

```mermaid
stateDiagram-v2
    [*] --> queued: launch tras precheck
    queued --> running: mark_running
    running --> succeeded: etapa terminada
    running --> failed: error de la etapa
    running --> canceled: cancel_job
    queued --> interrupted: arranque del proceso
    running --> interrupted: arranque del proceso
    succeeded --> [*]
    failed --> [*]
    canceled --> [*]
    interrupted --> [*]
```

## Decisiones tomadas

- Producto: Ferimenty. Identidad visual: kit Zeedatik (`_referencia/marca`).
- Solo historias narradas con voz en la primera etapa; comerciales sin voz después.
- Guion: Qwen3-4B instruct (rápido) y Qwen3-4B thinking con tope de razonamiento (el mismo modelo completa la respuesta con el razonamiento parcial).
- Generación de escenas (imágenes por código) en la Mac de 8 GB: Qwen3-4B instruct.
- Imágenes: el LLM genera código (HTML/CSS/SVG) que se captura como PNG con Chromium headless; ffmpeg ensambla el video. El render animado es opcional (contrato v11); no hay modelo de difusión.
- Datos del usuario: solo correo y nombre de usuario **en premium**; el plan gratis no exige cuenta (derecho anónimo por instalación, `install_id`; ver [18](18-plan-suscripcion-referidos-y-proteccion.md), 2026-11-19).

## Decisiones tomadas (ronda 2)

- Todo corre en UN SOLO VPS; sin Mac mini ni híbrido. La Mac del dueño es solo para desarrollo.
- Toda comunicación, interna y externa, por TLS (mTLS interno con CA propia).
- Login: contraseña (Argon2id) + código de un solo uso por correo para todos; el admin entra por el mismo formulario.
- Voz y escenas son pistas independientes; solo el ensamblado final las une.
- Dos modos: web (LLM integrado) y app local (cualquier LLM vía MCP).
- Correo: Resend primario + respaldo (Brevo/SES); Purelymail descartado para la app.
- MVP solo para mayores de 18 (recomendación de 09, pendiente de confirmar).
- Consentimiento de voz sin IP (solo fecha, versión del texto y hash de la muestra). Orden de construcción unificado en 04 §10.1.

- Menor detectado: suspensión inmediata + verificación humana corta (tope 72 h) + borrado; correo bloqueado con HMAC. Denuncia de voz: se baja automáticamente y queda bajada hasta que un humano decida (con contranotificación).
- Aceptaciones legales: registro inmutable por documento (fecha UTC, versión, hash); avisos de cambios con plazo y reaceptación para cambios sustanciales (aplicado en 04-10).
- Voces incluidas: 1 masculina + 1 femenina gratis, generadas con Kokoro y embedding de Pocket TTS (pendiente prueba auditiva).

## Decisiones tomadas (2026-11-18)

- TwIL-8B se evaluó localmente ([16](16-evaluacion-twil-local.md): muestras pequeñas; memoria al límite con swap de hasta ~5 GB y presión crítica en una condición; entre 6 y 20 veces más lento que Qwen3-4B según la condición; falló la validación con el prompt actual en 4 de 7 pruebas de la ronda 2). Se descarta por ahora en la Mac de 8 GB y, además, por su licencia no comercial en producción. Reevaluar en hardware más holgado. El modelo del dueño vive en `/Users/luisran/Documents/trinity/models` (ruta local; no se versiona ni se copia).
- El cuello de botella medido es el autor de escenas (N10: 2508 s para 13 escenas y 87 s de video, [15](15-verificacion-medios.md)); las velocidades en tokens/s están en [16 §3.2 y ronda 2](16-evaluacion-twil-local.md). Cualquier dimensionado de VPS o Mac debe partir de ahí y de [08](08-plan-de-benchmarks.md), que sigue sin medir un VPS.

## Decisiones tomadas (2026-11-19, dueño; detalle en [18](18-plan-suscripcion-referidos-y-proteccion.md))

- Gratis sin cuenta (`install_id`; reinstalar puede resetear la cuota, riesgo aceptado). Premium requiere cuenta.
- Premium puede generar sin conexión: lease de hasta 35 días, banner a 4 días del vencimiento.
- Día de cuota en UTC. Videos extra del referido son del invitado.
- IP con hash y sal rotativa aprobada, con retención corta. El borrador de privacidad documenta el hash y la máscara de integridad DD-10. Falta revisión legal.
- Fase A en un solo host «Ferimenty Cloud»; el VPS de IA solo si la lista de registro anticipado (cupo 50, 10 activos a la vez) lo justifica (Fase W).
- Distribución con SHA-256 y firma minisign propia, **permanente: DD-14 (2026-11-20) decidió que no habrá firma de código** (deroga DD-9) y el cobro no depende de ella. Guía para el usuario: [guía de instalación sin firma](guia-instalacion-sin-firma.md) (macOS y Windows; Windows sin probar). X6 cubre la portabilidad Windows/Linux y queda pendiente la prueba nativa de Windows.
- DD-11 aprueba la propuesta de reembolsos y bajas, con revisión jurídica pendiente. CA-7 quedó resuelta con la decisión vigente de distribución de DD-14. [Borrador de reembolsos](legal/politica-de-reembolsos-y-bajas.md).

## Decisiones tomadas (2026-11-20, dueño; detalle en [18](18-plan-suscripcion-referidos-y-proteccion.md))

- **DD-12, premium ilimitado en local:** sin ningún tope de videos, regeneraciones ni tickets en la app local y por MCP (el cómputo lo pone el usuario); los créditos mensuales existen solo en la web (Fase W). El gratis conserva 4 videos/día UTC, regeneración limitada y sin esfuerzo `high`. El anti-abuso del premium no usa cuotas.
- **DD-13, cuenta y cobro por la web.** La app abre el navegador, se vincula con Authorization Code y PKCE por loopback o con código de dispositivo, y consulta el estado del servidor hasta la confirmación. DD-14 fija la distribución sin firma oficial.

## Cloud, sitio y pagos (2026-11-21)

- **DD-16.** El dominio elegido es `ferimenty.com`. Compra o control del registro, DNS, HTTPS y correo quedan por acreditar antes de anunciar el sitio como operativo. Stripe Checkout alojado es el carril principal. PayPal Subscriptions enviará los pagos a la cuenta PayPal Business del titular y compartirá con Stripe el contrato de derechos y la confirmación verificada por el servidor. Se puede desarrollar con un proveedor simulado y luego probar en sandbox. Los micropagos requieren aprobación y solo afectan el costo. [Plan de suscripción](18-plan-suscripcion-referidos-y-proteccion.md), [cambios de sitio para PayPal](contratos/CAMBIOS-REQUERIDOS-SITIO-PAYPAL.md).
- **C1.** Base provisional congelada, con formatos y vectores Rust en el repositorio. Los estados, las ventanas y los responsables marcados PD se aplican como valores de desarrollo pendientes de confirmar. La comprobación de esquemas y las pruebas del servicio son hitos distintos. [Traspaso C1](contratos/HANDOFF-CODEX-CLOUD.md), [casos de aceptación](contratos/CLOUD-PRUEBAS-ACEPTACION.md).

| Tarea | Estado |
|---|---|
| X1 / X8 | [Router Cloud Rust](contratos/CLOUD-RUST.md) en `slice/cloud-core`. Registro, login, alta y PKCE verificados por HTTP con dobles; faltan persistencia, correo, CAPTCHA de autenticación y pruebas de recuperación y código de dispositivo. |
| X2a / X2b | Diseño para Stripe y PayPal con un puerto común y webhooks durables. El webhook PayPal permanece deshabilitado en el contrato. Faltan adaptadores comprobados, pruebas con Stripe en modo prueba y CT-PP en PayPal sandbox antes de habilitar cobros reales. |
| X3 / X7 | El despliegue Cloud requiere probar Mongo con transacciones, recuperación de backups, TLS y correo. [Opciones de hosting](23-hosting-barato-y-gratis.md). |
| X4 | Borradores disponibles. Quedan integración de PayPal en textos, datos del titular y revisión jurídica. Las pantallas corresponden a W3. |
| X5 | Revisión documental con seguimiento del avance de C1 y pagos. [Informe](20-revision-codex-plan-suscripcion.md). |
| X6 | Chromium y FFmpeg pasaron el chequeo cruzado Windows x64 y las pruebas de medios en macOS arm64. Faltan recorridos nativos Windows/Linux, instalación, voz y MCP. [Inventario X6](20-revision-codex-plan-suscripcion.md#x6-inventario-y-verificación-por-plataforma). |
| W1 / W3 | Build, enlaces y CSP comprobados. El checkout PayPal se verificó en navegador con Cloud simulado. Faltan conectar Cloud real, probar las pasarelas en sandbox y verificar la publicación. [Sitio y comandos](../web/README.md). |

La evidencia por entorno y los pendientes de publicación están en el [registro del 21 de noviembre](continuidad.md#cloud-contract-v1-sitio-y-pagos-2026-11-21).

## Los dos modos de uso y qué está verificado

| Modo | Verificado | No verificado |
|---|---|---|
| MCP (stdio y HTTP loopback, 24 herramientas, [guía](../deploy/mcp/README.md)) | Smoke con fakes, creación del proyecto y `run_all` conducidos por Ollama como cliente (reportado en la sesión del 2026-11-18; el resultado no está registrado en 15 ni hay artefactos en el repo), reensamblado de un proyecto real por Ollama ([15](15-verificacion-medios.md)). | Autoría completa del guion y de las escenas por un cliente MCP real (`write_script`, `define_beats`, `submit_scene_spec`); Claude Desktop real. En este modo la calidad de las escenas depende de la IA conectada. |
| App manual (HTTP + front, [bundle Mac](../deploy/macos/README.md)) | Perfil fake con 12 capturas del front a 390, 1100 y 1280 px; bundle con MP4 de 8 escenas (guion y voz simulados). | Flujo completo con Ollama real por la UI en un navegador. |

## Entorno de desarrollo (2026-11-18, comprobado en esta sesión salvo lo indicado)

- Mac M1 de 8 GB. Ollama 0.40.16 con `qwen3:4b-instruct-2507-q4_K_M`, `qwen3:4b-thinking-2507-q4_K_M` y `nomic-embed-text`. ffmpeg-full con libass en `/opt/homebrew/opt/ffmpeg-full/bin` (el filtro `subtitles` está presente). Brave 157.1.99.57; se captura por CDP porque el CLI `--screenshot` se cuelga (dato del dueño; no reproducido aquí).
- Rust: `rustup` instalado y `rust-toolchain.toml` fija 1.99.1; `cargo` no está en el PATH de la shell usada y no se compiló. No verificado que el árbol compile hoy.
- Disco: se liberaron ~24 GB borrando cachés de build (dato del dueño); `df` marca ahora ~25 GiB libres. El directorio de compilación compartido ya no existe, así que la próxima compilación es completa (`target/` del repo: 1,5 GB).
- Docker Desktop lo cerró el dueño durante las pruebas y no se reabrió; `docker ps` no puede conectar. El dueño revisará con `docker ps -a` si quedó algún contenedor detenido.

## Pendientes abiertos (lista única)

Decisiones del dueño:
- Plan de suscripción: CA-1, CA-3, CA-4 y Q24 son provisionales en C1. Confirmar Q1 y sus decisiones de precio, divisa y mercados, Q12 para la custodia de la raíz, Q26 para los textos legales, el estado operativo de A0 y las acciones de cuenta PayPal Business de Q30. CA-6 corresponde a la Fase W. [Preguntas del dueño](18-plan-suscripcion-referidos-y-proteccion.md#preguntas-abiertas-del-dueño-lista-única), [decisiones de C1](contratos/CLOUD-C1.md#8-decisiones-pendientes-del-dueño).
- Confirmar: MVP solo 18+; retención (video 21 d, voz 180 d, archivado 90 d, proyectos 18 m); TOTP del admin tecleado junto al código (ADM-05); sesiones (usuarios 14 d / 24 h inactividad; admin 8 h / 60 min), que suben el correo a ~20 por usuario/mes (SES como respaldo desde ~180 usuarios).
- Menor detectado: ¿verificación humana de hasta 72 h antes del borrado, o borrado automático? (recomendado: mantenerla).
- Prueba auditiva de las 2 voces incluidas (Kokoro `ef_dora` y `em_alex`/`em_santa`); preguntar a Kyutai la licencia de `lola`.
- Compartir el sistema propio de memoria para LLM; logo, favicons y OG de Ferimenty (no existen); paleta del preset `simple-eficaz` (02) a Zeedatik.

Técnicas (detalle y prioridades en el [backlog de continuidad](continuidad.md#mejoras-propuestas-backlog)):
- Autoría real del guion y las escenas por un cliente MCP; flujo completo por la UI con Ollama real; prueba con Claude Desktop.
- Guion por esfuerzo (contrato v8): implementado; pendientes la calibración de umbrales y banda con un crítico que discrimine, evaluación humana ciega y alto con n > 1. Mejoras de escenas de dos etapas tras la ronda 4 (plantillas con personajes grandes, límite de 160 caracteres, «N de cada M», fondos, rotulación) en el backlog de continuidad.
- Revisor de ortografía de títulos y validación de proporciones en escenas (propuesta, no implementada).
- Docker/VPS: imagen y Compose, perfil Linux con Qwen habilitado (también el modelo thinking), navegador y ffmpeg fijados para Linux, benchmarks de 08 en el VPS real antes de contratar.
- TTS con clonación aún no implementado: el perfil local usa `say`; el sidecar HTTP de Linux está definido pero no implementado. Fuentes y logo de Ferimenty faltantes.
- Atestación de voz: 4 párrafos en el texto legal vs 5 códigos en 05/09 y 5 conceptos en 06 VOZ-01; unificar.
- Diagramas Mermaid sin renderizar (04, 05, 08, 11, 13). Los de este índice sí se renderizaron el 2026-11-23.
- Fidelidad de escenas: F0 a F3 hechas y F4 a F7 parciales en `feat/fidelidad-escenas` ([estado](contratos/ESCENAS-FIDELIDAD.md#estado-de-implementación-2026-11-24-rama-featfidelidad-escenas-contrato-v10)); quedan plantillas, metáforas, `json_schema` por rol y segundo plano ([plan](contratos/ESCENAS-FIDELIDAD.md#7-plan-por-rebanadas)); depende del contrato v9 del editor por escena.
- Seguridad de entradas: ENT-1 a ENT-3 hechas ([contrato](contratos/SEGURIDAD-ENTRADAS.md)); quedan prompt injection en el modo LLM anfitrión y la validación de muestras de voz, ambas con disparador en el documento.
- Modo LLM anfitrión: implementar la cola de tareas y probarla con un cliente simulado, luego con Claude Code, Codex y Claude Desktop ([plan](contratos/MCP-LLM-ANFITRION.md#11-plan-por-rebanadas)).

Legales y proveedores:
- Revisión de abogado ([J] en 09, 13 y `legal/`; los borradores tienen campos `[POR COMPLETAR]`): jurisdicción y datos del titular; plazos de actualización (15/30 d), retención de aceptaciones (5/10 años), de reportes y de correos bloqueados (24 m); art. 50(2) AI Act; contenido sexual con menores; DMCA.
- Proveedores: precios de 10 de fuentes secundarias (confirmar); Resend + respaldo de correo; licencia de `lola`; licencia de TwIL si algún día se reconsiderara.
