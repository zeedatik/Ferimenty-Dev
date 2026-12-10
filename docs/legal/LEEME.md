# Documentos legales publicados en la app (`front/legal/`)

Páginas estáticas que sirve la app y que la persona acepta al empezar: [índice](../../front/legal/index.html), [acuerdo de usuario](../../front/legal/acuerdo-de-usuario.html), [términos y condiciones](../../front/legal/terminos-y-condiciones.html), [aviso de privacidad](../../front/legal/aviso-de-privacidad.html) y [avisos de terceros](../../front/legal/avisos-de-terceros.html). Versión vigente: **2026-12-10**. Son un **borrador sin revisión de abogado** y cada página lo dice arriba. Los borradores más largos de esta carpeta (`docs/legal/*.md`) son la base de trabajo para el abogado; estas páginas son la versión corta y en lenguaje llano que ve la persona.

Las páginas llevan solo CSS externo (`front/legal/legal.css`, que reutiliza `front/css/tokens.css`) y `tema.js` del front, por la CSP estricta. Para servirlas, el servidor tiene la ruta `/legal` (`crates/ferimenty-adapter-http/src/media.rs`, no compilada al escribir esto) y el mock `front/mocks/server.mjs` la permite.

## Marcadores `[PENDIENTE: …]` por completar

Cada uno aparece resaltado en las páginas. Para listarlos: `grep -o "\[PENDIENTE: [^]]*\]" front/legal/*.html`.

Datos de la empresa:

- Razón social completa de Zeedatik (acuerdo, términos, privacidad).
- Domicilio legal.
- RFC o identificación fiscal (términos).
- Correo de contacto legal, correo de privacidad y correo o formulario de denuncias (voz).
- Jurisdicción y ley aplicable.
- Fecha de entrada en vigor (en los tres documentos que la piden).
- Autoridad de protección de datos que se cite y plazo legal de respuesta a solicitudes ARCO.

Decisiones de negocio:

- Precios y países de venta definitivos (los términos no fijan precios; los toman de la página de planes).
- Proveedores de pago habilitados en producción, datos de la cuenta bancaria y tratamiento fiscal de la transferencia directa ([COBRO-TRANSFERENCIA-MANUAL](../contratos/COBRO-TRANSFERENCIA-MANUAL.md)).
- Duración del periodo de gracia de la licencia premium sin conexión.
- Tope de responsabilidad (número de meses) y plazos de aviso de cambios (días).
- Plazos de conservación de aceptaciones, registros e IP con hash.
- Lista de encargados del tratamiento (pagos, alojamiento, correo) y su ubicación.
- Plazos de respuesta de denuncias de voz y procedimiento de contranotificación; política de contenido y moderación definitiva.

Revisión de abogado: edad mínima y menores, titularidad del contenido generado por IA, política de reembolsos (propuesta DD-11: 7 días en el primer cobro) y derechos del consumidor por país, finalidades y bases del aviso de privacidad, terminación con reembolso proporcional.

Pendiente de otro trabajo: archivo con los avisos de copyright de las 312 bibliotecas de Rust antes de publicar el instalador (ver [THIRD-PARTY-NOTICES](../../THIRD-PARTY-NOTICES.md)).

## Cómo subir la versión

1. Elige la nueva versión con formato `AAAA-MM-DD` (por ejemplo `2027-01-15`).
2. En `front/legal/`, cambia `Versión 2026-12-10` en las cinco páginas (cada una la lleva en el encabezado y en el pie, y `index.html` también en «Versión vigente»). Una búsqueda y reemplazo sobre `front/legal/*.html` basta; comprueba con `grep -c "Versión NUEVA" front/legal/*.html`.
3. Cambia la constante de versión legal de la app que se compara con la aceptada por la persona (cuando se integre, vivirá en el dominio junto a `ATTESTATION_VERSION`; hoy no existe en el código). Debe coincidir carácter por carácter con el texto «Versión …» de las páginas.
4. Si cambió el texto de la atestación de voz, sube también `ATTESTATION_VERSION` y `ATTESTATION_ITEMS_ES` (`crates/ferimenty-domain`) y actualiza la cita en el acuerdo de usuario, sección 7; la prueba que compara con la [política de voz](politica-de-voz-clonada-y-consentimiento.md) debe seguir pasando.
5. Si el cambio es sustancial (precios, renovación, reembolsos, datos que salen del equipo), avisa con el plazo prometido y pide reaceptación.
6. Corre `python3 scripts/check-doc-links.py` y abre `/legal/` para revisar que las cinco páginas cargan sin errores de CSP.
