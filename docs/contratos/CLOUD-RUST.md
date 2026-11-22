# Ferimenty Cloud en Rust

`ferimenty-cloud-core` contiene los casos de uso y los puertos para persistencia, reloj, azar, correo y pagos. `ferimenty-cloud-adapter-http` compone el router Axum con dependencias explícitas. `ferimenty-cloud-testkit` se usa como dependencia de pruebas. El alcance verificable usa Axum en proceso, llaves de fixture, almacén transaccional en memoria y correo simulado. IOP-1 del [contrato C1](CLOUD-C1.md) verifica los formatos desde Node de forma independiente al servicio productivo en Rust.

## Corte HTTP

- Registro, login por correo en dos pasos, sesión, cierre y recuperación. El adaptador usa cookie `__Host-fsid` con `Secure`, `HttpOnly`, `SameSite=Lax`, origen exacto para las escrituras web, cabecera `X-CSRF-Token` en escrituras autenticadas y `Cache-Control: no-store`. El núcleo conserva los límites por red y cuenta. El uso productivo del registro requiere conectar la regla de CAPTCHA del contrato y el correo de entrega.
- Alta anónima con FPP1 y trabajo comprobado. Vinculación PKCE con destino loopback fijo, preparación del flujo de código de dispositivo y renovación de token. El adaptador conserva el cuerpo y toma el destino de la URI original. El núcleo combina el destino con su host configurado mediante `ferimenty_licensing::possession::http_destination`, compartido con IOP-1. La respuesta de la app incluye `hora_servidor` y una firma Ed25519 de sus bytes con `Ferimenty-Response-Signature`, codificada `kid.base64url(sig)` sin relleno.
- Lista W0 con consentimiento configurado, CAPTCHA por puerto, correo de confirmación, cupo transaccional y baja. Confirmar es un POST explícito. El adaptador limita el cuerpo y usa la IP del par. Antes de operar detrás de proxy se debe fijar el límite de confianza y comprobar que solo el proxy autorizado entregue la IP real del cliente. El acceso público requiere TLS y configuración operativa según [06](../06-plan-de-seguridad.md).

## Reproducción

Desde raíz, macOS arm64 con Rust 1.99.1, en perfil local de prueba:

```sh
cargo test --locked -p ferimenty-cloud-core -p ferimenty-cloud-testkit -p ferimenty-cloud-adapter-http
cargo test --locked -p ferimenty-testkit --test arch
cargo fmt --all -- --check
python3 -I scripts/check-doc-links.py
```

El recorrido HTTP prueba registro idempotente, respuesta uniforme de login, correo de un solo uso, rechazo por origen y CSRF, autenticación FPP1, licencia FRL1 gratis, firma de respuesta, PKCE y cierre de sesión. La prueba W0 comprueba que GET no confirme correo y que el POST produzca la bienvenida. El testkit cubre rollback de transacciones, cupo, baja, CAPTCHA y caducidad. Los flujos de recuperación y código de dispositivo expuestos conservan pendiente un recorrido HTTP propio.

## X2 · Lectura de estado e ingreso de eventos

El sitio puede consultar `GET /v1/suscripciones/estado/{intento_id}` con su sesión para recuperar solo el identificador y el estado guardado. Si el intento pertenece a otro titular o no existe, la respuesta es el mismo 404. Los resultados usan `Cache-Control: no-store`.

`WebhookVerifier` es el puerto de entrada de Stripe y PayPal. `Cloud::receive_webhook` exige la verificación por ese puerto antes de guardar el evento como pendiente, no guarda el cuerpo recibido y deduplica por proveedor e identificador. El router todavía carece de rutas de webhook. Faltan verificación real, persistencia durable, proceso de relectura y reconciliación, reembolsos, disputas, checkout y transición entre proveedores. La escritura del evento no modifica suscripciones ni derechos.

La licencia premium requiere el sellado real de P-9. Ante un derecho pagado y sin esa capacidad, la emisión devuelve 503 antes de rotar tokens o persistir una licencia. La prueba usa una factura sembrada en el almacén local. La renovación de un vínculo gratuito conserva el flujo previo.

## Cliente web sobre conexión local

```sh
cargo test --locked -p ferimenty-cloud-adapter-http --test web_loopback -- --ignored
```

En macOS arm64 con Rust 1.99.1 y Node.js 26.13.0, `web/tests/cloud-loopback.mjs` importó el `api.js` que usa el sitio y probó catálogo legal, registro, login por correo, sesión, logout y W0 contra Axum por TCP. La prueba usa puerto loopback efímero, correo y CAPTCHA en memoria y un pequeño jar de cookies para Node. El buzón de fixture existe solo en el ejecutable de prueba. Sigue pendiente probar el comportamiento de las cookies, la CSP y los vínculos en navegador.

**Vínculo en navegador.** El cliente de la app envía un hash de `state` al iniciar PKCE. El núcleo necesita el `state` original para validar y devolverlo al callback. `web/public/js/pages/link.js` recoge `req`, y `api.decisionApp` envía solo `decision`. La definición actual de `DecisionVinculo` no incluye `state`. El recorrido Rust verificó el intercambio con `state` y ha probado el destino loopback del 303. En la página, `fetch` con `redirect: manual` entrega una respuesta opaca y no navega al callback. El sitio necesita transportar `state` y acordar una navegación que conserve CSRF y la autoridad fija de loopback. Este punto no queda cubierto por el smoke Node.

## Pendientes para operación

Adaptadores persistentes y pruebas con Mongo, verificación de índices y TTL, CAPTCHA y correo productivos, secretos y rotación, configuración de proxy TLS y despliegue. X2 queda pendiente de integrar verificación con los proveedores y del trabajador para procesar y reconciliar los eventos. Los dobles de prueba deshabilitan pagos. Tampoco se exponen endpoints de emisión o activación de tickets en este corte. [OpenAPI](cloud-api.openapi.yaml) · [Plan](../18-plan-suscripcion-referidos-y-proteccion.md)
