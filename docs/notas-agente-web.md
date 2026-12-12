# Notas del agente WEB (landing, planes, cuenta, descarga)

Alcance: `web/` (las páginas se escriben en `web/src/pages/`; `web/public/**/*.html` se genera con `node web/scripts/build.mjs` y no se versiona). Sin pagos tocados.

## Qué cambió

- **Landing** (`inicio.html`): qué es, qué hace (voz de alta calidad, réplica de tu voz con consentimiento, escenas con movimiento real, estilos propios, Codex, Claude Code y Claude Desktop, modelo local opcional y gratis, proyectos en tu equipo), cómo empezar y resumen de planes. Sin motores internos ni «tokens».
- **Planes**: un solo plan de pago (Premium) y el gratis con 1 video al día sin cuenta o 4 con cuenta (día UTC). Premium sin tope de videos ni regeneraciones en local ni por MCP (DD-12). Códigos de invitación según DD-4. Lo que en el plan 18 está marcado `[D]` (pases de 90 días, 14 días para canjear, 4 cupones al año, etc.) aparece con la insignia «Propuesta»; la garantía de 7 días también.
- **Traspaso app a web a app** (contrato fijo): `activar` lee `?codigo=`, valida `ABCD-EFGH`, rellena el campo, quita el parámetro de la barra y no lo reenvía (`no-referrer`); no envía solo: la persona compara el código con el de la app y pulsa «Continuar». Sin sesión, `/entrar/` y `/registro/` conservan la ruta en `next`. `/activar/listo/?ok=1` muestra «Tu app quedó vinculada», cuenta regresiva de 5 s a `ferimenty://cuenta-vinculada`, botón «Abrir Ferimenty», botón para cancelar la apertura automática y la línea de ayuda. Sin `?ok=1` no promete nada.
- **Descarga**: Apple Silicon (DMG, aún sin versión publicada), Intel y Windows «Próximamente», requisitos (macOS 14, 8 GB recomendados, voz de unos 3 GB, modelo local opcional unos 3 GB más). Primera apertura: macOS 15 o posterior con Privacidad y seguridad; clic derecho solo en macOS 14 y sin probar.
- `modelo-local`: reescrita sin nombrar motores ni modelos (antes mostraba un perfil técnico con nombres internos).
- `docs/guia-instalacion-sin-firma.md` (se publica en `/instalacion/`): quitado FFmpeg, navegador y variable interna; el paso final ya no dice que abre `http://127.0.0.1`.
- `docs/legal/terminos-y-condiciones.md` 9.2: decía «[4] videos por día» sin cuenta; ahora 1 sin cuenta o 4 con cuenta.
- Pruebas: `web/tests/handoff.mjs` nuevo; `links.mjs` admite `ferimenty://cuenta-vinculada`; `shots.mjs` recorre el flujo del código y la cuenta regresiva.

## Decisiones y divergencias

- El encargo decía «clic derecho → Abrir». La guía existente dice que Apple lo retiró en macOS 15, así que la página lo deja solo para macOS 14 (sin probar) y usa «Abrir de todos modos».
- La cifra de regeneraciones del plan gratis (6 por video, 20 al día) es propuesta; la web dice «Limitada [POR CONFIRMAR]».
- El nombre «Conectar mi IA» es del botón de la app; el texto de recuperación no nombra botones de cuenta de la app porque aún no existen.
- Un esquema `ferimenty://` sin registrar deja un error en consola y la página se queda abierta (probado en Brave). En Safari puede mostrar un aviso propio del navegador; no se probó.

## Pendiente

- Primera versión publicada: archivos, SHA-256, clave minisign (`web/src/release.json`) y DNS/HTTPS de `ferimenty.com`.
- Registrar `ferimenty://` en el `.app` (agente de la app) y probar el traspaso real extremo a extremo.
- Textos públicos de `front/legal/` (app) nombran Ollama y Qwen3-TTS en el aviso de privacidad y avisos de terceros; revisar con el dueño si la regla de no nombrar motores aplica ahí.
- `docs/legal/*.md` sigue con muchos `[POR COMPLETAR]`; usan «esfuerzo `low`/`medium`» en jerga.
- Versión inglesa del sitio, comprobación de contraste en tema oscuro y lectores de pantalla.

## Datos que deben dar el dueño y el abogado

Dueño: razón social, domicilio, RFC, correo de contacto/privacidad/denuncias, jurisdicción, fecha de entrada en vigor, cifra de regeneraciones gratis, plazos de aviso de renovación, proveedores de pago habilitados en producción, confirmar las «Propuestas» de la página de planes.
Abogado: edad mínima y menores, reembolsos (7 días) y derechos del consumidor por país, finalidades y bases del aviso de privacidad, tope de responsabilidad, plazos de conservación, lista de encargados.
