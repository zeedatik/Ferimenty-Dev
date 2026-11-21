# Registro de continuidad

Este documento resume qué quedó implementado, cómo verificarlo y qué depende de la próxima entrega. Actualízalo junto con los Markdown afectados cuando cambie el comportamiento o expire una decisión.

## Alcance acordado

- Mantener el pipeline de historias en Rust con la identidad Zeedatik, el progreso en vivo y el editor de escenas. El LLM entrega specs por momento clave. Ferimenty las valida, genera PNG y ensambla un MP4 con voz y subtítulos.
- Entregar una web Docker con IA integrada en el VPS y una aplicación en Apple Silicon para ejecución local. Ambos destinos reutilizan el dominio y los casos de uso Rust. Un LLM externo puede dirigir el proceso por MCP.
- El modelo rápido usa Qwen3-4B instruct. En modo razonado, Qwen3-4B thinking aplica un presupuesto y el mismo modelo completa la respuesta con el razonamiento parcial al alcanzar el tope.
- El núcleo local utiliza SQLite y archivos. Las cuentas, la infraestructura pública y la voz clonada se tratan en los planes web y de consentimiento.

## Registro de cambios

| Entrega | Implementación y verificación |
| --- | --- |
| Núcleo N0–N4 | Contratos y casos de uso en Rust, fakes, playbook y validación de escenas, SQLite/FS, Ollama y medios. La primera composición local incluye `run` y los perfiles `fake`, `media`, `dev-mac` (`0c7db0b`). |
| Rutas y reloj de ffmpeg | `204668a` corrige rutas relativas y escape. `e656d2d` conserva el reloj al concatenar clips AAC. N9 confirmó 20 escenas, 78.533333 s de MP4 frente a 78.518250 s de WAV, ausencia de negro y subtítulos en tres muestras. `8632280` añade los verificadores reproducibles de medios y recursos. |
| HTTP N5 y front N6 | `7f79660` y `13d4a38` añaden API local, SSE con cursor y rangos para medios. Pasó el conjunto de rutas y errores, reanudación SSE y descargas parciales. `b0f2aa6` verifica 12 capturas en Brave contra el servidor, a 390, 1100 y 1280 px. `a5fe2a2` documenta y muestra las herramientas activas del perfil. Capturas en la ejecución local de `scripts/e2e.sh --profile fake --ui`. |
| MCP N7 y contrato v3 | `3844005` aporta 24 herramientas, siete prompts, recursos de mentoría, stdio y HTTP streamable. La prueba moderna validó una spec inválida y su corrección, 20 escenas y la exportación. También pasó stdio legado. MCP Inspector 2.15.0 listó 24 herramientas con el protocolo 2026-07-28. `9e97d57` monta MCP en el mismo servidor que HTTP y comparte la validación completa de escenas. [Contrato v3](contratos/CAMBIO-3.md). |
| Casos de prueba y compatibilidad | `6a8285a` y `0028dc1` verifican las rutas y errores HTTP sobre el contrato v3. `6fe989e` amplía la cobertura a 24 herramientas y guarda la [guía MCP](../deploy/mcp/README.md). El binario v3 leyó un proyecto SQLite creado en v2 con JSON idéntico. MCP HTTP integrado superó autenticación, validación de origen/host y ensamble con 20 beats. |
| Pipeline reproducible | `c5593ff` verifica que HTTP y MCP producen el mismo guion, estado, número de escenas y tamaño del MP4 con fakes. `654735d` añade al mismo script los perfiles de medios y real con salida de verificación, logs y muestras de memoria. |
| Modo de guion y contrato v4 | `e27ab75` permite elegir rápido o razonado desde el front, la CLI, HTTP y MCP. Los proyectos guardados sin el ajuste siguen en rápido. El mock de Ollama confirmó que el escritor y el crítico usan el presupuesto y que el mismo modelo completa la respuesta cuando se alcanza el tope. El razonamiento bruto no se guarda en proyectos, trabajos ni eventos. [Compatibilidad y perfiles](contratos/CAMBIO-4.md). |
| Bundle Apple Silicon | [Ferimenty.app](../deploy/macos/README.md) empaqueta el binario Rust release, el lanzador AppKit y los recursos del front. Se comprobó arranque con `dev-mac`, persistencia entre reinicios, MCP stdio y un MP4 de 8 escenas con captura y ffmpeg reales. Guion y voz simulados en la prueba del bundle. |
| Bundle Apple Silicon v6 | Código `ae3e870`, paquete local arm64 release `target/macos/Ferimenty-v6-ae3e870.app`. Pasó `deploy/macos/smoke-app.sh` con front empaquetado, cierre y persistencia SQLite entre reinicios. [Ruta, requisitos y verificación](../deploy/macos/README.md#bundle-de-contrato-v6). |
| Verificación N8–N10 y MCP con Ollama | `65c8a5c` registra N8, N9 y N10 (13 escenas, 87 s de video, 2508 s por CLI). `84ece56` (integrado en `58d5add`) registra el reensamblado por MCP con Ollama como cliente. `cacad88` prepara el control de Ollama sobre el motor real (`scripts/e2e.sh --profile real --mcp`). La creación y `run_all` por Ollama se reportaron como ejecutados el 2026-11-18; el resultado no está registrado en 15. |
| Evaluación local de TwIL-8B | `b278618` y `bb80d74` (en `bench/twil/` y [16](16-evaluacion-twil-local.md)): ronda 1 y ronda 2 con muestras pequeñas. Decisión del 2026-11-18: descartado por ahora (ver abajo). |

| Video v5 | `4cbed2c` agrega 9:16, 16:9, 1:1 y 4:5, lienzo nativo validado y variantes desde los PNG, WAV y tiempos del proyecto. Pruebas de Chromium/FFmpeg confirmaron las cuatro resoluciones con y sin subtítulos, sin modificar los 17 archivos originales ni los datos del proyecto. V5 abrió y exportó un proyecto de v4. El front y MCP pasaron sus recorridos de exportación. [Comandos y mediciones](video-exportaciones.md). |
| Descargas de variantes | Las exportaciones aparecen junto al maestro y muestran la opción de subtítulos guardada en cada trabajo. `/api/proyectos/{id}/renders` lista las URL bajo `/media` y añade el campo opcional para variantes documentadas en el historial. Pasaron `cargo test --locked -p ferimenty-adapter-http`, `node front/tests/contract.mjs` y `scripts/e2e.sh --profile fake --ui` con dos variantes 1080×1080 de subtítulos opuestos. |

- [Memoria de guion y dirección](contratos/MEMORIA-HISTORIA.md). El guionista guarda anclas por versión en SQLite, el autor toma solo el contexto del guion aprobado y MCP expone la lectura aprobada. La generación de PNG conserva SceneSpec y captura Chromium.

- [Dos planos y tope de PNG](contratos/CAMBIO-6.md). Cada beat conserva un WAV y puede sumar un segundo PNG solo para un antes/después alineado y con presupuesto disponible. Las exportaciones usan el mismo corte.

- [Escenas en dos etapas y contrato v7](contratos/ESCENAS-DOS-ETAPAS.md) ([cambio](contratos/CAMBIO-7.md)). El `SceneBrief` determinista (beat, memoria aprobada, estilo, tono, lienzo, catálogo) alimenta a un director de escena y luego al autor, con el mismo modelo y una sola carga pesada; es el modo predeterminado de los proyectos nuevos (`scene_authoring = two_stage`) y `single` queda para proyectos v6, fakes y diagnóstico. Brief y dirección se leen por `GET .../escenas/{beat}/brief` y el recurso MCP `.../brief`. Ronda 4 con Qwen3-4B instruct real (n = 6): 6/6 válidas al primer intento frente a 0/6, 56 s frente a 77 s de LLM por escena; ajustado sobre la misma muestra ([resumen](../bench/twil/ronda4/resumen.md)). `dev-mac` usa `keep_alive = "5m"`. Pendiente: edición de la dirección antes de regenerar y predeterminado por perfil.
- [Esfuerzo del guion y memoria enriquecida (contrato v8)](contratos/GUION-ESFUERZO.md) ([cambio](contratos/CAMBIO-8.md)). Implementado: esfuerzo `low|medium|high` (CLI `--effort`, HTTP, MCP, front; proyectos v4-v7 derivan de `modo_guion`), validadores de longitud, protagonista, gancho y cierre, crítico con rúbrica y vetos, extractor de memoria en dos pasos en `ScriptVersion.continuity` (re-extracción por hash al aprobar y acción manual) y `story_memory` intacta para las escenas. Ronda 5 con Qwen3-4B real ([resumen](../bench/twil/ronda5/resumen.md)): bajo 126 s, medio 520 s, alto 843 s (n = 1) para 60 s; memoria completa y consistente en 8/8; longitud en banda 2/4 (bajo) y 0/4 (medio, guiones cortos); el crítico puntúa ~10 siempre. No verificado: mejora de calidad de medio y alto, preferencia humana, binario v7 leyendo v8.

### Salvedades verificadas de la ronda 4 (resumen, [bench/twil/ronda4/resumen.md](../bench/twil/ronda4/resumen.md), y revisión visual del orquestador)

- La comparación 0/6 de `single` se debe al límite de 160 caracteres de `direction.composition`; no refleja la calidad de la imagen.
- `two_stage` se ajustó en 6 pasadas sobre las mismas 6 escenas (primer intento válido por pasada: 4, 3, 4, 6, 4 y 2 de 6; media aproximada 4,1). El 6/6 final está sobreajustado y no es una tasa esperable.
- Visualmente `two_stage` no mejora de forma clara. En la prueba n6, `single` dibuja dos personajes grandes con lupa y reloj y `two_stage` elige una infografía de iconos pequeños con mucho espacio vacío. La cifra «3 de cada 10» sigue solo en el título, el libro no aparece (no está en el catálogo) y ninguna variante muestra lugar ni época (el catálogo no tiene fondos).
- Beneficios medidos: unos 56,5 s frente a 77 s de LLM por escena y 440 frente a 1056 tokens generados.
- `keep_alive = "5m"` en `dev-mac`: el LLM solo se libera por el `unload` verificado (`keep_alive: 0` más confirmación por `/api/ps`) antes de abrir Chromium; la prueba de `behaviour.rs` comprueba ahora que no hay capturas con el LLM vivo.

## Decisiones de producto (2026-11-18)

- Escenas (fase de imágenes por código) en la Mac de 8 GB: Qwen3-4B instruct. Guion: Qwen3-4B instruct, o Qwen3-4B thinking con tope de razonamiento, donde el mismo modelo completa la respuesta con el razonamiento parcial.
- TwIL-8B queda descartado por ahora: en la [evaluación local](16-evaluacion-twil-local.md) (muestras pequeñas) la memoria llegó al límite con swap de hasta ~5 GB y presión crítica en una condición, fue entre 6 y 20 veces más lento y falló la validación con el prompt actual en 4 de 7 pruebas; además su licencia es no comercial. Reevaluar en hardware más holgado. El modelo vive en `/Users/luisran/Documents/trinity/models` (ruta local del dueño; no se versiona ni se copia).
- Rendimiento: N10 con Qwen real tardó 2508 s para 13 escenas y 87 s de video ([15](15-verificacion-medios.md)); las velocidades en tokens/s están en [16 §3.2](16-evaluacion-twil-local.md). El cuello de botella es el autor de escenas, no el ensamblado; el dimensionado de VPS y Mac debe partir de ahí.

## Modos de uso y qué está verificado

- MCP: 24 herramientas. Verificado: smoke con fakes, ensamblado y creación más `run_all` conducidos por Ollama (este último, reportado sin registro en 15). No verificado: autoría completa del guion y las escenas por un cliente MCP real, y Claude Desktop real. En este modo la calidad de las escenas depende de la IA conectada.
- App manual (HTTP y front): verificada con el perfil fake y capturas en Brave, y con el bundle Mac. No consta el flujo completo con Ollama real por la UI en un navegador.
- Entorno y pendientes consolidados: [README de docs](README.md#entorno-de-desarrollo-2026-11-18-comprobado-en-esta-sesión-salvo-lo-indicado) y [pendientes](README.md#pendientes-abiertos-lista-única).

## Mejoras propuestas (backlog)

Todas con estado «propuesta, no implementada». Origen: las pruebas de escenas de [16](16-evaluacion-twil-local.md). La mayoría de los fallos visibles son errores ortográficos en títulos que el validador no detecta (por ejemplo «POLLEN», «GRTA», «DRÓTOR») y, a veces, tamaños que contradicen la narración o títulos truncados.

| Prioridad | Propuesta | Estado |
|---|---|---|
| Alta | Derivar los títulos de la narración, o añadir un revisor de vocabulario y ortografía en `ferimenty-scene` | Parcial: la etapa 1 revisa vocabulario, tildes y concordancia básica de «N de cada M» (no detecta abreviaturas ni redundancias) |
| Media | Validar proporciones (el tamaño relativo de los elementos debe respetar lo que dice la narración) | Parcial: la dirección de dos etapas exige `large` y `small` y comprueba `scale` en la spec |
| Media | Autofix de campos mal ubicados, como `pose` dentro de `props` | Propuesta, no implementada |
| Alta | El director debería preferir plantillas con personajes grandes en vez de infografías de iconos pequeños | Propuesta, no implementada |
| Media | Ajustar o relajar el límite de 160 caracteres de `direction.composition` | Propuesta, no implementada |
| Media | Plantilla de datos «N de cada M» con figuras resaltadas (la cifra hoy queda solo en el título) | Propuesta, no implementada |
| Media | Fondos y ambientes en el catálogo (lugar y época hoy no se muestran) | Propuesta, no implementada |
| Baja | Rotulación sin abreviaturas («DR.») | Propuesta, no implementada |
| Media | Calibrar umbrales y banda del guion por esfuerzo; crítico que discrimine; evaluación humana ciega ([GUION-ESFUERZO](contratos/GUION-ESFUERZO.md)) | Implementado el esfuerzo (v8); calibración pendiente |
| Media | Autoría real de guion y escenas por un cliente MCP; flujo por la UI con Ollama real; prueba con Claude Desktop | Pendiente de verificar |

## Comandos

```sh
scripts/ci.sh
scripts/e2e.sh --profile fake --http
scripts/e2e.sh --profile fake --ui
scripts/e2e.sh --profile media
scripts/e2e.sh --profile real --seconds 60 --nodes 12 --force-approve
```

Los perfiles `media` y `real` conservan sus artefactos en el directorio que imprimen al iniciar. Añade `--out DIRECTORIO` para elegir su ubicación. Para usar un binario ya compilado, añade `--bin RUTA`. El campo `force_approve` se usa para diagnosticar el pipeline cuando el crítico queda debajo del umbral.

## Estado y pendientes

- [Latencia y presupuesto de Ollama](17-ollama-latencia.md) documenta la revisión de NextHelp, los límites por rol y una comparación controlada que conserva guion, segmentación y continuidad de 12 escenas.
- El adaptador verifica la descarga de Ollama en `/api/ps` antes de cambiar modelo o contexto y el ejecutor impide capturar si falla. Los mocks verificaron el orden de solicitudes, el plazo de descarga y que un fallo produce cero capturas. La exclusión entre procesos HTTP y MCP stdio es un hito independiente. [Verificación de descarga](17-ollama-latencia.md#descarga-confirmada)
- El perfil `dev-mac` comparte un archivo de turno entre HTTP, CLI y MCP stdio y verifica que Ollama esté libre antes de cargar un modelo o abrir Chromium. Los perfiles CPU pueden habilitarlo con una ruta común. [Turno local y reproducción](17-ollama-latencia.md#turno-local-entre-procesos)

- N8 pasó `scripts/ci.sh` con formato, Clippy estricto, pruebas Rust, licencias, arquitectura y el recorrido HTTP/MCP. Los dos transportes coincidieron en el guion, el estado `ENSAMBLADO`, los 20 nodos y el resultado MP4.
- El runner `scripts/e2e.sh --profile real --mcp` prepara la prueba de control Ollama desde un proyecto nuevo. Envía la creación y el inicio por MCP, sigue el trabajo y conserva MP4 y mediciones. El mock pasó. La corrida real de extremo a extremo y la autoría externa real son comprobaciones separadas. [Alcance y comandos](15-verificacion-medios.md#proyecto-nuevo-conducido-por-ollama-vía-mcp).
- [N10 por CLI](15-verificacion-medios.md#n10-con-ollama-y-voz-real) pasó con Ollama y voz real: 13 escenas, 92.31 % válidas al primer intento, MP4 de 87.4 s y cero solapes muestreados entre el navegador del pipeline y Ollama. Un cliente Ollama solicitó por MCP el ensamblado de los mismos recursos y obtuvo un segundo MP4 con idéntico SHA-256. Queda pendiente repetir por MCP la autoría real completa.
- El contrato v4 pasó `scripts/ci.sh` y repitió la comparación N8 con 20 nodos. En el perfil fake, CLI, HTTP y MCP verificaron la opción elegida y el front verificó el valor predeterminado. El binario v4 abrió un proyecto SQLite escrito por v3 y asignó `fast`. El modo razonado se verificó con Ollama simulado y con Qwen3-4B Thinking real en Mac. La etapa de guion terminó en 89.6 s, con score 9.0 y dos avisos al alcanzar el tope temporal de 64. Ollama descargó el modelo al terminar. El plan Docker/VPS aún debe habilitar el modelo en su servicio LLM.
- [Evaluación local de TwIL-8B](16-evaluacion-twil-local.md): en la Mac de 8 GiB funciona (IQ4_XS en sitio, sin presión crítica) pero con 3–5 % de memoria libre y hasta 5,4 GB de swap; con razonamiento acotado fue la mejor en escenas (6/6, n=6) y sin razonar peor que Qwen3-4B, y unas 5 veces más lento. Uso solo personal (licencia no comercial); no entra en producción. Decisión del 2026-11-18: TwIL queda descartado por ahora (ver «Decisiones de producto»).
- [Ronda 2 de TwIL vs Qwen con prompt detallado](16-evaluacion-twil-local.md#ronda-2-prompt-detallado-y-siete-pruebas-de-dificultad-creciente): parcial (n=7). Qwen válido al primer intento 7/7 con ambos prompts; TwIL 3/7 con el actual y 0/7 con el detallado v1, que perdió el esqueleto JSON; v2 no completado. Hojas en `bench/twil/ronda2/hojas/`.
- [Ronda 3](../bench/twil/ronda3/resumen.md): Qwen3-4B con el prompt detallado v2 (esqueleto restaurado) generó 12/12 escenas válidas al primer intento en los 4 estilos (3 pruebas), 22 s por escena, sin fallbacks; las specs son idénticas entre estilos y los fallos son de título, composición y tamaños. Decisión del dueño: se queda con Qwen y se descarta TwIL por ahora.
- Consulta [distribución](distribucion.md) para la entrega Docker y la distribución pública del bundle Mac, y [el plan de construcción](14-plan-construccion-nucleo.md) para los criterios de salida.

### Revisión X5 de suscripción y protección (2026-11-20)

- **Decisión y alcance.** [Revisión Codex X5](20-revision-codex-plan-suscripcion.md) contrasta los documentos 18, 19, 21, 22 y los borradores legales con el árbol local. Registra DD-9/DD-10/DD-11 como vigentes y mantiene CA-1, CA-3 y CA-4 como decisiones abiertas, con CA-6 diferida hasta la Fase W. Los contratos de Cloud y la implementación dependen de C1.
- **Resultado comprobado.** Revisión documental y estática sobre `main` en `35a87fa` (macOS arm64). El árbol tiene MCP HTTP local y carece de contrato y servicio Cloud. Los hallazgos distinguen el plan de las capacidades comprobadas en el repositorio. Los borradores de [privacidad](legal/politica-de-privacidad.md) y [licencia de uso](legal/contrato-de-usuario-licencia-de-uso.md) describen ahora la máscara RE-17 y su retención provisional de 90 días, separada de la versión del build.
- **Reproducción.** `rg -n 'DD-|CA-|FRL1|FTK1|RE-17|AUT-0[67]|C6' docs/18* docs/19* docs/06*` y `git diff --check`. El [informe](20-revision-codex-plan-suscripcion.md#verificación-de-esta-revisión) incluye el alcance y comandos adicionales. Las verificaciones Windows/Linux, Docker, Stripe y los controles de aceptación se documentan para su ejecución cuando existan sus dependencias.
- **Pendientes.** C1 debe cerrar estados y efectos de pago, contrato e idempotencia de tickets, UTC y saldo, alcance del lease y retención verificable. Antes de la implementación, confirmar decisiones bloqueantes de 18, responsables de endpoints, revisión legal/fiscal y alcance de firma por plataforma. El informe registra también qué puede prepararse en X1–X6.

### Núcleo de Ferimenty Cloud en desarrollo (2026-11-21)

- La rama `slice/cloud-core` conserva el avance Rust de `ferimenty-cloud-core` y el manifiesto de `ferimenty-cloud-testkit` sobre el contrato provisional de `4718603`. Los módulos presentes cubren puertos, configuración, autenticación, límites, instalaciones, dispositivos, vinculación, auditoría y licencias en desarrollo.
- **Comprobación.** En una copia de la rama base con los cambios locales, macOS arm64, Rust 1.99.1, `cargo metadata --no-deps --locked --format-version 1` se detuvo porque `ferimenty-cloud-testkit` carece de target. El núcleo también declara `subscriptions`, `tickets` y `waitlist`, cuyos archivos quedan pendientes. No hay adaptadores HTTP o Mongo ni una prueba IOP-1 en esta rama. [Contrato provisional](contratos/CLOUD-C1.md) · [IOP-1](contratos/HANDOFF-CODEX-CLOUD.md#5-prueba-de-interoperabilidad-que-codex-debe-construir-iop-1)
- **Pendientes.** Completar el workspace y el lockfile, alinear el contrato con `main`, ejecutar IOP-1 y probar el servicio y sus adaptadores. Este avance queda en su rama de trabajo para continuar la implementación.
