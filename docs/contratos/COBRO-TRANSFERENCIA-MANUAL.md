# Cobro por transferencia directa (activación manual)

Estado: **implementado de punta a punta con Cloud simulado** (2026-12-08): núcleo (`ferimenty-cloud-core::transfer`), rutas HTTP, contrato OpenAPI, opción en `/cuenta/suscripcion/` y bloque «Transferencias directas» en el panel de soporte. Apagado por defecto: se activa con `FERIMENTY_CLOUD_TRANSFER=1` en el servicio y `MOCK_TRANSFER=1` en el mock. Faltan los datos reales de la cuenta, el aviso por correo antes de vencer y la revisión legal del texto. Hoy el Cloud cobra con Stripe (solo modo de prueba) y PayPal a través del puerto `PaymentProvider`; el recorrido de pago **no se ha probado de punta a punta con dinero real**. Para no depender de la aprobación de una pasarela, se añade un tercer método: **transferencia a la cuenta del negocio con activación manual**, que el dueño estima en 6 a 48 horas.

## Flujo
1. El usuario elige «Transferencia» en `/planes/` y recibe los datos de la cuenta del negocio y una **referencia única**: su **correo asociado a la cuenta de Ferimenty** más un código corto del intento (`FER-XXXX`), que va en el concepto. El correo solo no basta para casar el pago (puede haber dos intentos o un cambio de correo); el código evita ambigüedades.
2. Se crea un **intento pendiente** con importe, plan y caducidad (por ejemplo 7 días). La web muestra «pendiente de confirmación» y el plazo estimado.
3. Quien administra confirma el pago en el panel de soporte que ya existe en `/cuenta/` (rol administrador): busca por correo o código, marca el intento como pagado y se activa el derecho por el periodo contratado.
4. El usuario recibe un correo de confirmación. **Sin renovación automática**: se avisa antes de vencer y se vuelve a pagar con una referencia nueva.
5. Un intento sin pago caduca solo; una transferencia que llega tarde se activa manualmente con registro.

## Qué cambia en el código
- `Provider::Transfer` en `ferimenty-cloud-core::subscriptions`, y un `TransferProvider` que implementa `PaymentProvider`: `create_checkout` crea el intento y devuelve las instrucciones en vez de una URL de pago; `fetch_subscription` lee el estado del intento; `create_portal` y `cancel_at_period_end` no aplican.
- Operación de soporte «confirmar transferencia» (solo rol administrador, con registro de auditoría: quién, cuándo, importe, referencia) y «rechazar o caducar».
- Web: tarjeta de método de pago, pantalla de instrucciones y estado «pendiente», y la acción en el panel de soporte. `proveedores_habilitados` ya permite anunciar solo los métodos activos.
- Pruebas: creación del intento, confirmación por administrador, caducidad, una confirmación repetida no activa dos veces, un usuario sin rol no puede confirmar, y la referencia no revela datos de otros usuarios.

## Qué hay que decidir y comprobar con el banco o la pasarela (no lo afirmo yo)
- Los datos reales de la cuenta del negocio y su formato (en México, una CLABE interbancaria para SPEI) y si el banco permite poner el correo como concepto: algunos bancos limitan caracteres y el correo puede quedar cortado, en cuyo caso el código `FER-XXXX` es lo que casa el pago.
- El tratamiento fiscal y los comprobantes del ingreso, con quien lleve la contabilidad.
- **Stripe en producción:** exige verificar el negocio, activar las claves reales, un secreto de webhook de producción y un punto de entrada público para los webhooks. Antes de pedirlo, el recorrido completo (registro, vínculo, cobro, renovación, cancelación y revocación) debe pasar en modo de prueba, con `stripe listen` reenviando los webhooks a un Cloud local (no hace falta exponer nada) y después en el servidor de pruebas.
- Términos y política de reembolsos para el método manual, y quién atiende las confirmaciones dentro del plazo prometido.

## Orden recomendado
Primero el E2E de Stripe y PayPal en modo de prueba, y la transferencia manual a la vez (cuesta poco y desbloquea cobrar sin esperar la aprobación). La producción de Stripe se pide cuando el E2E pase.


## Lo implementado (2026-12-08)
- **Rutas.** `POST /v1/suscripciones/transferencia` (cuenta con sesión y CSRF; 404 si el método está apagado), `POST /v1/web/soporte/transferencias/{codigo}/confirmar` (cuerpo `{importe_recibido_minor}`) y `.../rechazar`; ambas solo con rol administrador. `GET /v1/suscripciones/mia` ahora informa `proveedores_habilitados` y `proveedor`.
- **Interruptor.** `CloudConfig.transfer_enabled` (falso por defecto, verdadero en las pruebas). El servicio lo lee de `FERIMENTY_CLOUD_TRANSFER=1`.
- **Web.** Tarjeta «Transferencia bancaria» en la suscripción: el texto de la casilla dice que es un solo pago, sin renovación y con activación manual de 6 a 48 horas, y la pantalla de resultado muestra importe, concepto copiable y vencimiento. En Mi cuenta, el administrador escribe código e importe y confirma o rechaza.
- **Pruebas.** 7 del núcleo, 1 de HTTP (código, concepto con correo, administrador, importe equivocado, cuerpo con campos de más) y el comprobador de contrato de la web (428 comprobaciones, 0 fallos).

## Pendiente y divergencias que encontré
- **Datos de la cuenta.** La web dice que «el equipo publica los datos de la cuenta»; no hay CLABE ni banco en el código. Hay que decidir dónde se publican (texto de la página, o un campo de configuración) y quién los mantiene.
- **Texto legal.** La aceptación sigue siendo la del documento `renovacion_automatica` (el catálogo de pago exige las mismas casillas). La etiqueta de la casilla ya aclara que no hay renovación, pero conviene un documento propio para la transferencia; es decisión de quien revise lo legal.
- **Aviso de vencimiento.** No hay correo antes de vencer; `lapsed` solo libera un pago nuevo al terminar el periodo.
- **Ofertas.** La web envía `oferta_id` como `premium-mensual-usd` y existen precios en MXN; `OFFERS` en el núcleo solo tiene `premium-mensual-usd-v1` y `premium-anual-usd-v1`. Es una divergencia previa que afecta también a Stripe; con Cloud real el pago devolvería 422 hasta alinear los identificadores.
- **`proveedor` en el cuerpo del checkout.** El esquema de la web lo envía y `CheckoutSolicitud` del núcleo no lo acepta (`deny_unknown_fields`). También previo. La transferencia no lo usa.
