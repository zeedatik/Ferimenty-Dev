# Sitio de Ferimenty en desarrollo

El sitio estático genera las páginas desde `web/src/pages/`, los borradores de `docs/legal/` y la guía de instalación. `web/public/` contiene el código cliente, los estilos y los recursos de marca. El HTML compilado, las cabeceras, el sitemap y las capturas se guardan como salida local. `ferimenty.com` es el dominio objetivo de DD-16. DNS, HTTPS y el manifiesto de descargas se verifican al publicar.

## Probar localmente

```sh
node web/scripts/build.mjs
node web/tests/links.mjs
node web/tests/csp.mjs
node web/tests/contract.mjs
node web/tests/shots.mjs exito
```

El último comando utiliza Brave headless por CDP. Ejecuta el checkout desde la UI y guarda el estado confirmado en `web/tests/shots/exito-390.png`, `exito-1100.png` y `exito-1280.png`. En macOS arm64 con Node 26.13.0, el build generó 35 archivos. Pasaron 1.084 comprobaciones de enlaces, 224 de CSP y 352 del contrato con Cloud simulado, que ejercitó 25 rutas del OpenAPI. Brave completó el flujo mock de PayPal, verificó la reaceptación al cambiar de método y mostró la confirmación en los tres tamaños.

Para explorar el sitio con Cloud simulado, ejecuta `MOCK_AUTOLOGIN=1 MOCK_PAYPAL=1 node web/mocks/server.mjs` y abre `http://127.0.0.1:8788/cuenta/suscripcion/`. Sin `MOCK_PAYPAL=1` se ofrece solo tarjeta. Las dos opciones usan una página local de aprobación simulada, sin llamadas a pasarelas. Aprobar la prueba genera una confirmación simulada independiente de la navegación de retorno.

## Alcance de pagos

- Stripe y PayPal usan `POST /v1/suscripciones/checkout` con el proveedor elegido. La web anuncia los métodos devueltos por `proveedores_habilitados`. Si falta el campo, conserva Stripe. Si Cloud devuelve una lista vacía, oculta el checkout.
- La pantalla de estado consulta `GET /v1/suscripciones/estado/{intento_id}` con sesión y descarga la confirmación únicamente tras recibir `confirmado`. Los tres accesos de retorno abren el mismo flujo de lectura. Peticiones a intentos ajenos e inexistentes reciben 404. El mock y el sitio mantienen el identificador fuera de referencias HTTP.
- Mi cuenta ofrece el portal para Stripe y permite solicitar la cancelación de PayPal con acceso hasta el final del período pagado. La garantía del primer cobro se ofrece según el campo de elegibilidad. La renovación siguiente y los cambios de plan o proveedor requieren el flujo de sucesora de Cloud.
- El campo opcional de proveedores y la ruta web de estado son extensiones provisionales aditivas de W3. Falta conectar Cloud real y pasar E2E de autenticación, vinculación, renovación, cancelación y pagos de prueba con cada proveedor. El contrato mantiene el webhook de PayPal deshabilitado para producción.
- El sitio conserva tres rutas propuestas para referidos, borrado de cuenta y verificación del correo. Quedan sin contrato Cloud y son demostraciones en el mock. Los textos del sitio están en español. Faltan la versión inglesa de la interfaz, los datos definitivos del titular y la revisión de los borradores legales.

[Traspaso de Cloud](../docs/contratos/HANDOFF-CODEX-CLOUD.md) · [Cambios requeridos para DD-16](../docs/contratos/CAMBIOS-REQUERIDOS-SITIO-PAYPAL.md)
