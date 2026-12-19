# Sitio de Ferimenty en desarrollo

El sitio estático genera las páginas desde `web/src/pages/`, los borradores de `docs/legal/` y la guía de instalación. `web/public/` contiene el código cliente, los estilos y los recursos de marca. El HTML compilado, las cabeceras, el sitemap y las capturas se guardan como salida local. `ferimenty.com` es el dominio objetivo de DD-16. DNS, HTTPS y el manifiesto de descargas se verifican al publicar.

La cabecera de todas las páginas muestra «by Zeedatik» junto al nombre Ferimenty. El generador de páginas mantiene esa cabecera compartida.

El build se verifica en `web/public/` y la entrega estática local se guarda en `releases/Web/`. [Carpeta local de releases](../docs/distribucion.md#carpeta-local-de-releases).

## Probar localmente

```sh
node web/scripts/build.mjs
node web/tests/links.mjs
node web/tests/csp.mjs
node web/tests/contract.mjs
node web/tests/handoff.mjs
node web/tests/shots.mjs exito
```

El último comando utiliza Brave headless por CDP. Ejecuta el checkout desde la UI y guarda el estado confirmado en `web/tests/shots/exito-390.png`, `exito-1100.png` y `exito-1280.png`. En macOS arm64 con Node 26.13.0, el build generó 35 archivos. Pasaron 1.084 comprobaciones de enlaces, 224 de CSP y 352 del contrato con Cloud simulado, que ejercitó 25 rutas del OpenAPI. Brave completó el flujo mock de PayPal, verificó la reaceptación al cambiar de método y mostró la confirmación en los tres tamaños.

Para explorar el sitio con Cloud simulado, ejecuta `MOCK_AUTOLOGIN=1 MOCK_PAYPAL=1 node web/mocks/server.mjs` y abre `http://127.0.0.1:8788/cuenta/suscripcion/`. Sin `MOCK_PAYPAL=1` se ofrece solo tarjeta. Las dos opciones usan una página local de aprobación simulada, sin llamadas a pasarelas. Aprobar la prueba genera una confirmación simulada independiente de la navegación de retorno.

## Promoción de Zeedatik

`/cuenta/` carga el catálogo y los cupones desde el backend. Seleccionar una red activa el campo de usuario correspondiente y marca el botón con un contorno. Los titulares pueden canjear varios cupones disponibles en una sola operación. El panel de revisión aparece con rol administrador. El backend valida sesión, rol, origen, CSRF y titularidad. Para reproducir la revisión real y verificar avisos de correo en archivo, consulta [la prueba local](../deploy/cloud/README.md#promoción-de-zeedatik-en-local). `node web/tests/shots.mjs cuenta` verifica la selección y el contorno con el mock en tres anchos.

## Soporte en Mi cuenta

La misma URL `/cuenta/` incorpora **Usuarios y actividad** cuando la sesión obtiene el rol administrador del backend. El panel pagina las cuentas de 50 en 50, permite buscar por correo o nombre exacto, indica el estado y muestra totales de altas, cuentas activas y Premium por origen. Soporte puede corregir el nombre de usuario con unicidad, enviar un enlace al buzón verificado, suspender o reactivar cuentas. La API de soporte queda restringida por rol y las mutaciones comprueban origen y CSRF. La recuperación mantiene la comprobación de posesión del buzón y las operaciones dejan una referencia en auditoría. Las contraseñas y enlaces de recuperación no se muestran al administrador.

`node web/tests/shots.mjs admin` abre la misma página en tres resoluciones con una sesión de prueba. La [prueba HTTP local](../scripts/e2e-cloud-social.mjs) comprueba operaciones de soporte con cuentas sintéticas y MongoDB, incluida la revocación de sesión tras suspender y reactivar.

## Alcance de pagos

- Stripe y PayPal usan `POST /v1/suscripciones/checkout` con el proveedor elegido. La web anuncia los métodos devueltos por `proveedores_habilitados`. Si falta el campo, conserva Stripe. Si Cloud devuelve una lista vacía, oculta el checkout.
- La pantalla de estado consulta `GET /v1/suscripciones/estado/{intento_id}` con sesión y descarga la confirmación únicamente tras recibir `confirmado`. Los tres accesos de retorno abren el mismo flujo de lectura. Peticiones a intentos ajenos e inexistentes reciben 404. El mock y el sitio mantienen el identificador fuera de referencias HTTP.
- Mi cuenta ofrece el portal para Stripe y permite solicitar la cancelación de PayPal con acceso hasta el final del período pagado. La garantía del primer cobro se ofrece según el campo de elegibilidad. La renovación siguiente y los cambios de plan o proveedor requieren el flujo de sucesora de Cloud.
- El campo opcional de proveedores y la ruta web de estado son extensiones provisionales aditivas de W3. Falta conectar Cloud real y pasar E2E de autenticación, vinculación, renovación, cancelación y pagos de prueba con cada proveedor. El contrato mantiene el webhook de PayPal deshabilitado para producción.
- El sitio conserva tres rutas propuestas para referidos, borrado de cuenta y verificación del correo. Quedan sin contrato Cloud y son demostraciones en el mock. Los textos del sitio están en español. Faltan la versión inglesa de la interfaz, los datos definitivos del titular y la revisión de los borradores legales.

[Traspaso de Cloud](../docs/contratos/HANDOFF-CODEX-CLOUD.md) · [Cambios requeridos para DD-16](../docs/contratos/CAMBIOS-REQUERIDOS-SITIO-PAYPAL.md)

## Vincular la app

En `/vincular/` se muestra la solicitud del equipo después de iniciar sesión y escribir su código. El backend registra la decisión y el cliente de integración consulta el resultado por HTTPS. Los enlaces a `/app/acceso/` muestran el acceso a la pantalla de código. [Contrato de Cloud](../docs/contratos/CLOUD-RUST.md#cliente-web-sobre-conexión-local).

## Traspaso desde la app

La app abre `https://ferimenty.com/activar/?codigo=ABCD-EFGH`. `activar` lee `?codigo=`, valida el formato, rellena el campo, quita el parámetro de la barra de direcciones y no lo envía a nadie (referrer `no-referrer`). Si no hay sesión, `/entrar/` conserva la ruta en `next` y vuelve. Al aprobar, `/activar/listo/?ok=1` muestra «Tu app quedó vinculada», cuenta 5 segundos y abre `ferimenty://cuenta-vinculada`, con botón «Abrir Ferimenty» y opción de cancelar la apertura automática. `node web/tests/handoff.mjs` prueba el formato, el HTML y que los textos públicos no nombren motores internos.

## Sitio servido por Cloud de producción

Los formularios consultan `/turnstile-sitekey.txt` para cargar el widget en registro, acceso, recuperación y lista de espera. nginx incluye la CSP de producción para el widget. El servidor valida cada token. El servidor de desarrollo conserva sus propios adaptadores y la prueba de CSP del sitio estático. El primer acceso confirma el correo con el código de ocho dígitos. [Configurar publicación](../deploy/server/prod/README.md).

En producción, **Mi cuenta** identifica el Premium permanente de los dos dominios verificados. El panel de administración carga dentro de esa misma página para el correo configurado y muestra el plan efectivo por cuenta. [Configuración y alcance](../deploy/server/prod/README.md#premium-permanente-y-administración).
