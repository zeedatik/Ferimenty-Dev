# Cambios requeridos en el sitio y en el servicio de nube por PayPal (DD-16)

Fecha: 2026-11-21. Para quien construye `web/` (slice `sitio-web`) y el servicio de nube (slice `cloud-core`). **Este archivo no edita `web/` ni `crates/`**: solo lista lo que deben recibir. Fuente: [doc 18, DD-16](../18-plan-suscripcion-referidos-y-proteccion.md), [`CLOUD-C1.md` H-20](CLOUD-C1.md), [`cloud-api.openapi.yaml`](cloud-api.openapi.yaml), [`cloud-state-machines.md` §7](cloud-state-machines.md#7-paypal-subscriptions-mapeo-al-estado-de-dominio).

**Decisión que lo motiva.** PayPal es el segundo método de pago, además de Stripe, y los pagos deben llegar a la cuenta de PayPal del dueño. **Un enlace público tipo PayPal.me o un botón de pago único no sirve** para la suscripción (no es recurrente y no permite saber qué cuenta o instalación pagó). Se usa PayPal Subscriptions por API, con aprobación del usuario en PayPal.

## 1. Flujo (igual que DD-13)

1. La app abre el navegador en `https://ferimenty.com/cuenta/suscripcion?intento=<id>` (sin cambios en la app).
2. En la sección de suscripción el usuario elige plan, marca las casillas y pulsa **«Pagar con tarjeta»** (Stripe) o **«Pagar con PayPal»**.
3. La web llama `POST /v1/suscripciones/checkout` con `proveedor: "paypal"`; Cloud crea la suscripción por API y devuelve `checkout_url` (enlace de aprobación de PayPal). El navegador va a PayPal.
4. El usuario aprueba; PayPal vuelve a `https://ferimenty.com/v1/suscripciones/paypal/retorno?intento=<id>` (o `/cancelacion`), que responde 303 a `https://ferimenty.com/cuenta/suscripcion/estado?intento=<id>`.
5. El webhook (`POST /v1/webhooks/paypal`) confirma; la página de estado muestra la confirmación; la app solo consulta `GET /v1/app/suscripcion/estado` hasta `confirmado` (sin cambios).

## 2. Sitio (`web/`, W1/W3)

| # | Cambio | Detalle |
|---|---|---|
| S-1 | Botón «Pagar con PayPal» | Junto a «Pagar con tarjeta», en la sección de suscripción. Solo visible si `GET /v1/suscripciones/mia` o la oferta indica `paypal` habilitado; si no, oculto (no deshabilitado sin explicación). Es un botón propio que llama a Cloud: **no** se incrusta el botón del SDK de PayPal ni un enlace PayPal.me |
| S-2 | Mismas casillas | Las siete casillas de §10.9 del doc 18 y el texto con precio, moneda, periodicidad, fecha del primer cobro y descriptor se aplican igual; el descriptor y el texto dicen que el cobro lo hace PayPal. Sin casillas no se crea la suscripción |
| S-3 | Aviso previo a la redirección | «Vas a ir a PayPal para aprobar el pago recurrente. No cierres la app. Si PayPal no te devuelve aquí, tu pago puede tardar unos minutos en confirmarse». Sin prometer conversión de divisa: PayPal puede convertir según tu cuenta |
| S-4 | Página de estado `/cuenta/suscripcion/estado?intento=<id>` | Estados del intento: `creado`, `en_navegador`, `pagado_pendiente_webhook`, `confirmado`, `cancelado`, `expirado`, `fallido` (mensajes de §10.10). Consulta con backoff (no confirma nada por sí misma). `confirmado` muestra la confirmación conservable (`GET /v1/suscripciones/confirmacion/{intento_id}`) y «vuelve a la app» |
| S-5 | Retorno de PayPal | **No hay página nueva que decida nada**: el retorno lo atiende la API (303). Si el sitio quiere un mensaje propio para `cancelacion`, lo muestra la página de estado con `cancelado` |
| S-6 | Gestión de la suscripción | Con PayPal **no hay Customer Portal**: la cuenta muestra plan, `periodo_actual_fin`, método (PayPal) y los botones «Cancelar suscripción» (`POST /v1/suscripciones/cancelar`) y «Solicitar reembolso» (`POST /v1/suscripciones/reembolso`). Texto de cancelar con PayPal: «Se cancela de inmediato en PayPal y no se cobra más; conservas el acceso hasta el <fecha>. Para volver a suscribirte hay que crear una suscripción nueva» |
| S-7 | Cambio de plan o de método de pago | Si ya hay una suscripción activa (Stripe o PayPal), `409 suscripcion_activa`: ofrecer «Cambiar a PayPal/tarjeta/anual al terminar tu periodo (<fecha>)». La web cancela la actual al fin del periodo y crea la sucesora; mostrar que **no habrá doble cobro** |
| S-8 | Cupones de referidos | Si el método es PayPal, la pantalla de referidos muestra el cupón como «X días de Premium» (`dias_credito`) en lugar de «30 % / 40 % de descuento» (PayPal Subscriptions no aplica cupones; PD-13) |
| S-9 | Legales | Política de privacidad: PayPal como procesador; guardamos IDs de suscripción y transacción y una huella irreversible del pagador, **no** tu correo ni nombre de PayPal. Política de reembolsos: el reembolso a PayPal vuelve a tu cuenta de PayPal; la ventana técnica es de 180 días. Términos: aprobar la suscripción en PayPal autoriza cobros recurrentes hasta cancelar. Precios en la página de planes: la moneda explícita también para PayPal |
| S-10 | Seguridad | CSP: permitir navegación a `paypal.com` (no scripts de PayPal); `Referrer-Policy` sin enviar el `intento` a terceros; ningún dato de PayPal en la app ni en cookies |
| S-11 | Idiomas y accesibilidad | Textos nuevos en es/en; el botón con nombre accesible «Pagar con PayPal»; estados anunciados con `aria-live` |

## 3. Servicio de nube (`crates/ferimenty-cloud`, X2a/X2b)

| # | Cambio | Detalle |
|---|---|---|
| N-1 | Puerto `PaymentProvider` | Una interfaz común (crear suscripción o sesión, leer objeto, cancelar, reembolsar, listar transacciones y disputas, verificar webhook) con dos adaptadores: Stripe y PayPal; más un **adaptador falso** para pruebas. El dominio no importa tipos de PayPal |
| N-2 | Esquemas | Aplicar los cambios de `cloud-mongo-schemas/`: `proveedor` y IDs externos únicos por proveedor, `huella_pagador_hmac`, `estado_proveedor_raw`, `sucede_a`, `intentos_pago.proveedor_ref`, `cupones.forma = dias_credito`, índice único de `suscripciones{cuenta_id}` que excluye las ya canceladas al fin del periodo |
| N-3 | Rutas nuevas | `GET /v1/suscripciones/paypal/retorno`, `GET /v1/suscripciones/paypal/cancelacion`, `POST /v1/suscripciones/cancelar`; `proveedor` en `POST /v1/suscripciones/checkout` y en `SuscripcionMia` |
| N-4 | Webhook | `POST /v1/webhooks/paypal`: cuerpo en bruto, verificación fail-closed (`verify-webhook-signature` con el `webhook_id` del entorno), persistir antes de 2xx, 503 si PayPal o Mongo fallan; el trabajador relee la suscripción y sus transacciones y recalcula; duplicados y desorden tolerados |
| N-5 | Mapeo | Tabla de estados y eventos de `cloud-state-machines.md` §7; la página de retorno no concede derechos |
| N-6 | Reconciliación | Añadir PayPal al job nocturno y a `POST /v1/admin/reconciliacion` (suscripciones, transacciones por rango de fechas, reembolsos, disputas y reenvío de eventos perdidos) |
| N-7 | Reembolsos y cancelación | `captures/{id}/refund` total o parcial con `PayPal-Request-Id` = `idem`; cancelar suscripción por API; comisión retenida como peor caso |
| N-8 | Configuración | Variables por entorno: `PAYPAL_ENV` (sandbox o live), `PAYPAL_CLIENT_ID`, `PAYPAL_CLIENT_SECRET`, `PAYPAL_WEBHOOK_ID`, IDs de plan por oferta (tabla `ofertas`); secretos solo en el gestor del servidor; sandbox y live nunca mezclados |
| N-9 | Privacidad | No persistir `subscriber.email_address`, `name` ni `shipping_address`; descartar tras leer; registros sin el cuerpo completo del webhook (solo `payload_hash`) |
| N-10 | Alertas | Fallos de verificación de firma de PayPal, eventos sin procesar > 5 min, diferencias de la reconciliación, tasa de disputas (incluye PayPal), suscripciones `APPROVAL_PENDING` sin cierre |

## 4. Qué no cambia

La app local (no tiene formularios de pago ni nuevas URLs: abre el mismo `…/cuenta/suscripcion`), la licencia, los tickets, el motor de derechos (`derechos = f(estado)`) y el polling `GET /v1/app/suscripcion/estado`.

## Estado de W3 (2026-11-21)

La rama del sitio reproduce S-1 a S-6 y S-10 contra Cloud simulado, con interfaz en español. El OpenAPI añade `SuscripcionMia.proveedores_habilitados` opcional y `GET /v1/suscripciones/estado/{intento_id}`, autenticada por sesión web. Esta consulta exige el titular del intento, da 404 uniforme para un intento ajeno o inexistente y devuelve `Cache-Control: no-store`. Los retornos mantienen el 303 a la página de estado. El adaptador Cloud real, los cambios programados de S-7, el contrato web para referidos de S-8, las versiones legales aprobadas de S-9 y el inglés de S-11 quedan pendientes. [Pruebas y comandos](../../web/README.md).

## 5. Orden sugerido

1. Servicio: N-1, N-2 y el adaptador falso (se pueden empezar ya). 2. Sitio: maqueta de S-1, S-4 y S-6 contra respuestas simuladas. 3. Sandbox de PayPal cuando el dueño entregue las credenciales sandbox. 4. Producción: cuenta Business verificada, webhook live y pruebas CT-PP-* en verde.
