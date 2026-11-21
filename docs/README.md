# Ferimenty — Documentación base

Ferimenty genera videos de historias con IA local. El núcleo implementado usa Rust hexagonal, SQLite y un front HTML/CSS/JS. El diseño de la web para VPS añade MongoDB y un reverse proxy con TLS.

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
| 12 | [Voces incluidas gratis](12-voces-incluidas.md) | Hecho; pendiente prueba auditiva (aplicado a 04/05) |
| 13 | [Procedimientos: menores y denuncias de voz](13-procedimientos-menores-y-denuncias.md) | Hecho y aplicado a 04/05/06/09/10 |
| 14 | [Plan de construcción del núcleo](14-plan-construccion-nucleo.md) | N0–N10 verificados con el alcance indicado en el propio documento (autoría real por MCP y Claude Desktop sin verificar). Contrato Rust v8. |
| 15 | [Verificación de medios reales](15-verificacion-medios.md) | N9, corrida CLI N10 y ensamblado por MCP verificados. |
| 16 | [Evaluación local de TwIL-8B](16-evaluacion-twil-local.md) | Medido en la Mac de 8 GiB frente a Qwen3-4B (muestras pequeñas; solo uso personal, licencia no comercial). Descartado por ahora. |
| 21 | [Pagos para LATAM y EE. UU., base fiscal y firma de código](21-pagos-latam-usa-y-fiscal.md) | Comparativa de pasarelas (Stripe MX, PayPal con micropagos, MoR, tiendas) con neto por cobro, requisitos de alta en México, preguntas para el contador, firma Apple/Windows y punto de equilibrio recalculado (2026-11-19). No es asesoría fiscal. Integrado en el doc 18 (2026-11-20). Firma oficial: **DD-14 (2026-11-20) la elimina (no habrá firma de código; deroga DD-9)**; el §4 queda como referencia opcional futura y el §5 usa el escenario sin firma como base (equilibrio 6 pagantes); el cobro es solo por la web (DD-13); nuevo §2.7 con lo que Stripe pide del sitio. La sensibilidad de la revisión previa está en [20](20-revision-codex-plan-suscripcion.md). |
| 19 | [Antiingeniería inversa y blindaje del MCP](19-antiingenieria-inversa-y-mcp.md) | Plan de seguridad del cliente local, MCP y licencias (RE/MCP/LIC); solo planeación, sin implementar. Gratis sin cuenta, lease premium y día UTC. Máscara RE-17 con retención corta (DD-10) y propuesta de reembolsos y bajas aprobada, pendiente de revisión legal (DD-11). **DD-12:** el premium local y el MCP no tienen topes de uso (solo autenticación y anti-abuso). **DD-13:** vinculación de la app con la cuenta web (LIC-19..LIC-22, MCP-26, T-16..T-19, P-23..P-28) y firma como recomendación, no requisito de cobro (§7.4). |
| - | [Escenas en dos etapas (contrato v7)](contratos/ESCENAS-DOS-ETAPAS.md) · [CAMBIO-7](contratos/CAMBIO-7.md) | Implementado y predeterminado de proyectos nuevos. Medido con Qwen3-4B (n = 6, ronda 4) con salvedades: ajustado sobre la misma muestra y sin mejora visual clara (ver [continuidad](continuidad.md#salvedades-verificadas-de-la-ronda-4-resumen-benchtwilronda4resumenmd-y-revisión-visual-del-orquestador)). |
| - | [Diseño: esfuerzo del guion y memoria enriquecida](contratos/GUION-ESFUERZO.md) · [prompts](contratos/prompts-guion/README.md) | Implementado (contrato v8, [CAMBIO-8](contratos/CAMBIO-8.md)) y medido con Qwen3-4B ([ronda 5](../bench/twil/ronda5/resumen.md), n = 4 por esfuerzo, alto n = 1). El crítico 4B puntúa casi siempre 10: no se demuestra que medio o alto mejoren la historia. |
| 18 | [Plan de suscripción, referidos y protección](18-plan-suscripcion-referidos-y-proteccion.md) | Plan (solo planeación, 2026-11-20): abre con las decisiones del dueño (DD-1..DD-15), la **lista única de preguntas abiertas** (bloqueantes y diferibles; la nueva **Q27, dominio y registrador**, bloquea), las instrucciones para Codex (orden de lectura, tareas que empiezan ya y las que esperan: X1-X8, W3; Claude C1-C7, W1; dueño A0), las contradicciones abiertas CA-1, CA-3, CA-4 y CA-6 (CA-2, CA-5 y CA-7 cerradas) y la sección «Firma: decisión pendiente» (cerrada: DD-14 deroga DD-9); integra pagos ([21](21-pagos-latam-usa-y-fiscal.md): Stripe México, PayPal micropagos, equilibrio base de 6 pagantes sin firma; 12/19/42 solo como referencia con firma) y reembolsos y bajas ([22](22-politica-reembolsos-y-piratería-análisis.md), §10.9). **DD-12:** premium ilimitado en local (los topes solo en la web, Fase W). **DD-13:** cuenta y cobro solo por la web (§4.4, §7.6 vinculación por loopback con PKCE y código de dispositivo, §10.10 cobro y polling) **DD-14:** no habrá firma de código (permanente por ahora; RE-40..RE-45 permanentes). **DD-15:** aclaración de límites (créditos solo en la web: 1, 1.5 y 2 por video; 40 al mes en el premium web). Supuestos S1-S50 y preguntas Q1-Q29. La revisión [20](20-revision-codex-plan-suscripcion.md) es anterior a DD-12..DD-14 y lleva una nota de actualización. |
| 20 | [Revisión Codex del plan de suscripción](20-revision-codex-plan-suscripcion.md) | Revisión documental X5. Incluye hallazgos por severidad, decisiones vigentes y provisionales, condiciones de C1, preparación X1–X6 y sensibilidad económica. |
| 22 | [Política de reembolsos y baja por piratería: análisis](22-politica-reembolsos-y-piratería-análisis.md) | Análisis y recomendación (2026-11-20): garantía de 7 días sin penalización, sin reembolso por insatisfacción después, tabla por jurisdicción con lo verificado, textos de casillas ES/EN. Cambios aplicados a 18, 19, 05 y los borradores legales; aprobada por el dueño como propuesta (DD-11, Q25 cerrada), pendiente de revisión legal. No es asesoría legal; revisar con abogado. |
| 23 | [Hosting barato y gratis](23-hosting-barato-y-gratis.md) | Investigación (2026-11-20): requisitos reales del servicio (siempre activo, webhooks de Stripe y PayPal, polling), comparativa de front estático, back (Oracle Always Free, GCP, AWS, Fly, Railway, Render, Koyeb, Cloudflare, VPS) y base (Atlas M0 con límites verificados, Mongo propio, SQLite/PostgreSQL), arquitecturas A/B/C con costo a 100/1.000/10.000 usuarios, dominio `ferimenty.com` (sin registrar al 2026-11-20), recomendación por fase (≈ USD 5.5-6.5/mes, equilibrio 5 pagantes) y checklist de despliegue. |
| — | [Guía de instalación sin firma (macOS y Windows)](guia-instalacion-sin-firma.md) | Guía para el usuario final (2026-11-20, DD-14): canal oficial, SHA-256 y minisign, Gatekeeper y SmartScreen, problemas, desinstalación. macOS verificado con fuentes de Apple; Windows **pendiente de probar**; clave pública y dominio por publicar |
| - | [Borrador: política de reembolsos, cancelación y bajas](legal/politica-de-reembolsos-y-bajas.md) | Borrador legal con `[POR COMPLETAR]`; revisar con abogado. Los demás borradores de `legal/` recibieron los cambios de suscripción, `install_id`, IP con hash, Stripe y baja por piratería (2026-11-20). |
| - | [Contrato Cloud C1 (provisional)](contratos/CLOUD-C1.md) | Contrato de la nube de Ferimenty: [OpenAPI](contratos/cloud-api.openapi.yaml) (58 operaciones), [esquemas Mongo](contratos/cloud-mongo-schemas/), [máquinas de estado](contratos/cloud-state-machines.md), [pruebas de aceptación](contratos/CLOUD-PRUEBAS-ACEPTACION.md), [formatos de licencias](contratos/LICENCIAS-FORMATOS.md) (crate `ferimenty-licensing`), [pendientes](contratos/CLOUD-C1-PENDIENTES.md) y [handoff a Codex](contratos/HANDOFF-CODEX-CLOUD.md). **Propuesta, no decisión:** CA-1 = A, CA-3 = B y CA-4 = 15 min / 12 h (PD-1..PD-3) y PD-4..PD-12 siguen pendientes del dueño. DD-14: sin firma de código. |
| - | [Registro de continuidad](continuidad.md) | Vivo: cambios con hashes, estado verificado, backlog de mejoras. |
| - | [Destinos de distribución](distribucion.md) | Vivo: web en Docker/VPS y bundle Mac. |

## Decisiones tomadas

- Producto: Ferimenty. Identidad visual: kit Zeedatik (`_referencia/marca`).
- Solo historias narradas con voz en la primera etapa; comerciales sin voz después.
- Guion: Qwen3-4B instruct (rápido) y Qwen3-4B thinking con tope de razonamiento (el mismo modelo completa la respuesta con el razonamiento parcial).
- Generación de escenas (imágenes por código) en la Mac de 8 GB: Qwen3-4B instruct.
- Imágenes: el LLM genera código (HTML/CSS/SVG) que se captura como PNG con Chromium headless; ffmpeg ensambla el video. No hay render animado ni modelo de difusión.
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

- Gratis sin cuenta (`install_id`; reinstalar puede resetear la cuota, aceptado); premium con cuenta y Stripe.
- Premium puede generar sin conexión: lease de hasta 35 días, banner a 4 días del vencimiento.
- Día de cuota en UTC. Videos extra del referido son del invitado.
- IP con hash y sal rotativa aprobada, con retención corta. El borrador de privacidad documenta el hash y la máscara de integridad DD-10. Falta revisión legal.
- Fase A en un solo host «Ferimenty Cloud»; el VPS de IA solo si la lista de registro anticipado (cupo 50, 10 activos a la vez) lo justifica (Fase W).
- Distribución con SHA-256 y firma minisign propia, **permanente: DD-14 (2026-11-20) decidió que no habrá firma de código** (deroga DD-9) y el cobro no depende de ella. Guía para el usuario: [guía de instalación sin firma](guia-instalacion-sin-firma.md) (macOS y Windows; Windows sin probar). X6 cubre la portabilidad Windows/Linux y queda pendiente la prueba nativa de Windows.
- Reembolsos, baja por piratería y pagos/fiscal: [política](legal/politica-de-reembolsos-y-bajas.md), [22](22-politica-reembolsos-y-piratería-análisis.md) y [21](21-pagos-latam-usa-y-fiscal.md), integrados en el plan 18 (2026-11-20). Q25 y CA-7 están cerradas por DD-11 y DD-9 (esta derogada por DD-14). Falta revisión legal y fiscal antes de aplicar la política y abrir el cobro.

## Decisiones tomadas (2026-11-20, dueño; detalle en [18](18-plan-suscripcion-referidos-y-proteccion.md))

- **DD-12, premium ilimitado en local:** sin ningún tope de videos, regeneraciones ni tickets en la app local y por MCP (el cómputo lo pone el usuario); los créditos mensuales existen solo en la web (Fase W). El gratis conserva 4 videos/día UTC, regeneración limitada y sin esfuerzo `high`. El anti-abuso del premium no usa cuotas.
- **DD-13, cuenta y cobro solo por la web:** la app nunca procesa pagos ni pide contraseña; abre el navegador en el dominio oficial (`ferimenty.<dominio>`, **aún no existe: lo compra el dueño**) y se vincula con Authorization Code + PKCE por loopback y, de respaldo, código de dispositivo. El pago es Stripe Checkout alojado y la app solo consulta hasta que el webhook confirma. DD-14: no habrá firma de código; el cobro no depende de ella.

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
- Plan de suscripción: la lista única de preguntas (las que aún bloquean trabajo y las diferibles) está al inicio del [doc 18](18-plan-suscripcion-referidos-y-proteccion.md); incluye CA-1, CA-3, CA-4, CA-6, Q1, Q12 y la nueva **Q27 (nombre del dominio y registrador; acción A0 del dueño)**; CA-5, CA-7, Q23 y Q25 se cerraron con DD-9..DD-11 y Q13, Q14 y Q28 con DD-14 (2026-11-20). Puede esperar Q29 (passkeys).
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
- Diagramas Mermaid sin renderizar (04, 05, 08, 11, 13).

Legales y proveedores:
- Revisión de abogado ([J] en 09, 13 y `legal/`; los borradores tienen campos `[POR COMPLETAR]`): jurisdicción y datos del titular; plazos de actualización (15/30 d), retención de aceptaciones (5/10 años), de reportes y de correos bloqueados (24 m); art. 50(2) AI Act; contenido sexual con menores; DMCA.
- Proveedores: precios de 10 de fuentes secundarias (confirmar); Resend + respaldo de correo; licencia de `lola`; licencia de TwIL si algún día se reconsiderara.
