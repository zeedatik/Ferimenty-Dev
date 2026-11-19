# Ferimenty — Documentación base

Ferimenty genera videos de historias con IA local. El núcleo implementado usa Rust hexagonal, SQLite y un front HTML/CSS/JS. El diseño de la web para VPS añade MongoDB y un reverse proxy con TLS.

Para retomar el trabajo, consulta el [registro de continuidad](continuidad.md), los [destinos de distribución](distribucion.md) y la [guía MCP](../deploy/mcp/README.md).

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
| 11 | [Modo local y MCP](11-modo-local-y-mcp.md) · [Guía de uso MCP](../deploy/mcp/README.md) | Hecho |
| 12 | [Voces incluidas gratis](12-voces-incluidas.md) | Hecho; pendiente prueba auditiva (aplicado a 04/05) |
| 13 | [Procedimientos: menores y denuncias de voz](13-procedimientos-menores-y-denuncias.md) | Hecho y aplicado a 04/05/06/09/10 |
| 14 | [Plan de construcción del núcleo](14-plan-construccion-nucleo.md) | N0–N8 verificados. El núcleo abre el front local y ofrece [MCP para Claude Desktop y clientes locales](../deploy/mcp/README.md). Contrato Rust v3. |
| 15 | [Verificación de medios reales](15-verificacion-medios.md) | N9, corrida CLI N10 y ensamblado por MCP verificados. |
| 16 | [Evaluación local de TwIL-8B](16-evaluacion-twil-local.md) | Medido en la Mac de 8 GiB frente a Qwen3-4B (solo uso personal; licencia no comercial). |

## Decisiones tomadas

- Producto: Ferimenty. Identidad visual: kit Zeedatik (`_referencia/marca`).
- Solo historias narradas con voz en la primera etapa; comerciales sin voz después.
- Guion: Qwen3-4B instruct (rápido) y Qwen3-4B thinking con tope de razonamiento.
- Imágenes: el LLM genera código (HTML/CSS/SVG) que se captura como PNG con Chromium headless; ffmpeg ensambla el video. No hay render animado ni modelo de difusión.
- Datos del usuario: solo correo y nombre de usuario.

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

## Pendientes abiertos

Solo del dueño:
- Confirmar: MVP solo 18+; retención (video 21 d, voz 180 d, archivado 90 d, proyectos 18 m); TOTP del admin tecleado junto al código (ADM-05); sesiones (usuarios 14 d / 24 h inactividad; admin 8 h / 60 min) que suben el correo a ~20 por usuario/mes (SES como respaldo desde ~180 usuarios).
- Menor detectado: ¿se mantiene la verificación humana de hasta 72 h antes del borrado, o borrado automático? (recomendado: mantenerla).
- Prueba auditiva de las 2 voces incluidas (Kokoro `ef_dora` y `em_alex`/`em_santa`); preguntar a Kyutai la licencia de `lola`.
- Compartir el sistema propio de memoria para LLM.
- Logo, favicons y OG de Ferimenty (no existen).
- Ajustar paleta del preset `simple-eficaz` (02) a Zeedatik.

Del abogado ([J] en 09, 13 y legal/): jurisdicción y datos del titular; plazos de actualización (15/30 d), retención de aceptaciones (5/10 años), de reportes y de correos bloqueados (24 m); art. 50(2) AI Act; contenido sexual con menores; DMCA; revisión de todos los borradores.

Técnicos:
- Atestación de voz: 4 párrafos en el texto legal vs 5 códigos en 05/09 y 5 conceptos en 06 VOZ-01; unificar.
- Benchmarks reales (08) antes de contratar VPS; precios de 10 son de fuentes secundarias.
- Diagramas Mermaid sin renderizar (04, 05, 08, 11, 13); revisar en un visor.
- ffmpeg con libass solo se necesita al construir el ensamblado.
