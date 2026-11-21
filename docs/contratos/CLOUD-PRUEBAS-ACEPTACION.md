# Pruebas de aceptación del contrato de la nube (C1)

`CLOUD_CONTRACT_VERSION = 1`. Casos Given/When/Then por área, con identificador `CT-<área>-<n>`. Se ejecutan en **modo de prueba** de Stripe (Stripe CLI), con Mongo en replica set de un miembro y reloj inyectado. Los ejecuta C7 (E2E) y los equipos X1/X2/X8/C6 como pruebas de contrato contra [`cloud-api.openapi.yaml`](cloud-api.openapi.yaml) y [`cloud-mongo-schemas/`](cloud-mongo-schemas/). Las pruebas de enlace de docs/18 §11.2 (AC-1..AC-12) siguen vigentes y no se repiten aquí. Contrato: [`CLOUD-C1.md`](CLOUD-C1.md).

Criterio de salida común: cada caso pasa de forma repetible 20 veces seguidas; los de concurrencia, con 50 repeticiones y 16 hilos.

## Trazabilidad hallazgo → prueba

| Hallazgo | Casos |
|---|---|
| H-01 | CT-WH-1 … CT-WH-10 |
| H-02 | CT-DR-1 … CT-DR-11 |
| H-03 | CT-TK-1 … CT-TK-5 |
| H-04 | CT-TK-6 … CT-TK-15 |
| H-05 | CT-LS-1 … CT-LS-9 |
| H-06 | CT-TM-1 … CT-TM-6 |
| H-07 | CT-VN-1 … CT-VN-9 |
| H-08 | CT-AC-1 … CT-AC-8 |
| H-09 | CT-LG-1 … CT-LG-8 |
| H-10 | Fuera de C1a (X6). Sin caso |
| H-11 | CT-RS-1, CT-RS-2 |
| H-12 | CT-TM-6, CT-IN-3 |
| H-13 | CT-MCP-1 … CT-MCP-7 |
| H-14 | CT-CO-1 … CT-CO-7 |
| H-15 | CT-RF-1 … CT-RF-8 |
| H-16 | CT-PV-1 … CT-PV-3 |
| H-20 (DD-16, PayPal) | CT-PP-1 … CT-PP-16, CT-WH-8 |
| H-17 | CT-IN-1, CT-IN-2 |
| H-18 | CT-CR-1 … CT-CR-5 |
| H-19 | CT-UT-1 … CT-UT-5 |

## Webhooks y reconciliación (H-01)

| ID | Given | When | Then |
|---|---|---|---|
| CT-WH-1 | Un `charge.refunded` firmado | El proceso muere justo tras persistir el evento y antes de aplicarlo; reinicio | El evento sigue `pendiente`/`en_proceso` vencido, se reclama y se aplica una sola vez; `derechos` converge |
| CT-WH-2 | `invoice.paid` llega después de `customer.subscription.deleted` y después de un `charge.refunded` | Se procesan en ese orden | El estado final es el mismo que con el orden natural (el trabajador relee los objetos) |
| CT-WH-3 | Un evento aplicado cuya respuesta 2xx se perdió | Stripe lo reentrega | Responde 2xx, sin segundo efecto, `derechos.version` no cambia |
| CT-WH-4 | El proveedor devuelve error persistente al releer | Pasan 8 intentos con backoff | Estado `fallido`, `alerta_emitida = true`; reencolar tras corregir lo aplica |
| CT-WH-5 | Un efecto `stripe_reembolso` con caída tras llamar al proveedor | El outbox reintenta con la misma `idem_ext` | Existe un solo reembolso en Stripe y el efecto queda `hecho` |
| CT-WH-6 | Dos eventos distintos describen el mismo reembolso (misma `clave_economica`) | Se aplican ambos | Un solo registro en `reembolsos` (`refund_ref` único) y un solo efecto sobre derechos; el segundo termina `sin_cambio` |
| CT-WH-7 | Un webhook de suscripción cancelada, un reembolso `fallido` y una disputa abierta se perdieron | Corre la reconciliación completa | Se crean eventos `origen = reconciliacion`; el estado converge con el proveedor; no se limita a suscripciones activas |
| CT-WH-8 | Dos solicitudes concurrentes de Checkout de la misma cuenta (una con Stripe, otra con PayPal) | Se ejecutan a la vez | Solo una reserva el intento pagable (índice único parcial); la otra recibe 409 `intento_en_curso` |
| CT-WH-9 | Mongo no disponible | Llega un webhook | 503; Stripe reintenta; al volver se persiste y aplica; nunca 2xx sin persistir |
| CT-WH-10 | Firma inválida o fuera de tolerancia | Llega un webhook | 400 sin detalle y **sin** crear documento |

## Derechos (H-02)

| ID | Given | When | Then |
|---|---|---|---|
| CT-DR-1 | Suscripción `active` cuya primera factura sigue `abierta` | Se calculan derechos y se pide licencia | `plan_efectivo = gratis`; no se emite lease |
| CT-DR-2 | Factura pagada de 14.99 | Reembolso parcial de 3.00 con `extingue_derecho = false` | El derecho no cambia; compensación registrada |
| CT-DR-3 | Suscripción pagada y 3 días premium de referido | Reembolso de garantía extintivo | La fuente pagada termina; la fuente `dias_referido` sigue; `did`/`jti` revocados |
| CT-DR-4 | Reembolso aprobado y enviado | El proveedor responde `failed` | El acceso **no** se restablece solo; alerta y tarea humana; un `ajuste_admin` auditado sí lo restablece |
| CT-DR-5 | Disputa abierta que suspendió la fuente | Cierra `ganada` | `f` produce de nuevo la fuente; `revocaciones` con `levantar`; licencia nueva con otro `jti` |
| CT-DR-6 | Disputa abierta | Cierra `perdida` | Fuente revocada como reembolso extintivo; señal `pago` en `bajas` |
| CT-DR-7 | Disputa abierta sobre el cargo | Se solicita reembolso del mismo cargo | 409 `disputa_abierta`; sin reintegro duplicado |
| CT-DR-8 | Periodo ya vencido | Reembolso de esa factura | Sin cambio en derechos vigentes; `compensacion_historica` |
| CT-DR-9 | Factura pagada de un periodo ya vencido llega tarde | Se aplica | No concede derechos; `facturas` actualizada |
| CT-DR-10 | Propiedad (500 permutaciones de los mismos hechos) | Se evalúa `f` | Mismo resultado y mismo `entrada_hash`; `f` no lee reloj ni red |
| CT-DR-11 | `past_due` de un periodo pagado hasta D | Se calcula el lease | `exp = min(D + 3 d, iat + 35 d)`: una sola gracia |

## Tickets: vigencias, consumo y commit atómico (H-03, H-04)

| ID | Given | When | Then |
|---|---|---|---|
| CT-TK-1 | Ticket `emitido` con `exp_activacion` en 1 s | Activar y expirar corren a la vez | Exactamente uno gana: o `activado` o `expirado_sin_activar` (con reposición); nunca ambos |
| CT-TK-2 | Activación confirmada y respuesta perdida | La app reintenta con la misma operación | Misma respuesta (`reintento_idempotente = true`), sin transición ni descuento |
| CT-TK-3 | Ticket `activado` | Otra operación intenta activarlo | 409 `ticket_ya_activado` |
| CT-TK-4 | Ticket `completado` | Se reintenta `completar` con la misma operación | Mismo resultado; un solo asiento `ticket_completado` |
| CT-TK-5 | Ticket vigente del proyecto | `POST /v1/tickets` con otra operación | Devuelve el mismo ticket (`reutilizado = true`); sin nuevo descuento; las exportaciones existentes no piden ticket |
| CT-TK-6 | Gratis con 3 videos hoy | 16 hilos piden el 4.º | Exactamente 1 ticket; los demás 403 `cuota_diaria_agotada`; `videos = 4` |
| CT-TK-7 | Un `videos_extra` restante | 16 hilos lo piden (con cupo diario agotado) | Un solo consumo; `restante = 0` |
| CT-TK-8 | Commit confirmado y respuesta perdida | Reintento con el mismo `idem` | Devuelve el ticket guardado; no hay segundo asiento |
| CT-TK-9 | Ticket `emitido` en su segundo exacto de vencer | Llegan `anular` y el barrido de expiración | Una sola reposición (`repone_asiento_id` único) |
| CT-TK-10 | Ticket emitido a las 23:50 UTC del día D y vencido a las 00:05 de D+1 | Expira sin activar | La unidad se repone en el `dia_utc` D; el contador de D+1 no cambia |
| CT-TK-11 | Ticket que consumió un bono que caducó antes de la expiración | Expira sin activar | No se repone; no se crea saldo en el periodo actual |
| CT-TK-12 | Ticket de video activo en el dispositivo | Se pide otro de otro proyecto | Rechazado por el índice único parcial |
| CT-TK-13 | Ticket `emitido` con TTL de 35 d imposible | Se inspecciona `purgar_en` | Ausente mientras `emitido`/`activado`; presente solo tras terminal |
| CT-TK-14 | Fallo forzado entre el descuento y la inserción del ticket | Se emite | Transacción abortada: ni descuento, ni reserva, ni asiento |
| CT-TK-15 | Ticket `activado` que cruza las 12 h sin cierre | Pasa el plazo | `expirado_activado`, la unidad queda consumida y no se repone |

## Lease y posesión (H-05)

| ID | Given | When | Then |
|---|---|---|---|
| CT-LS-1 | Suscripción pagada hasta D | Se emite lease | `exp = min(D + 3 d, iat + 35 d)` |
| CT-LS-2 | Cobro de renovación fallido (mora) | Se renueva | Una sola gracia; sin segunda suma |
| CT-LS-3 | Cuenta con disputa o baja nivel 1 | Se renueva | `exp <= iat + 7 d` |
| CT-LS-4 | Lease con `premium_hasta_nominal` en 10 d y `exp` en 6 d | Se evalúa el banner | Aparece a los 2 d antes de `exp` (4 d antes del menor) |
| CT-LS-5 | Lease vigente | Reinicio del equipo sin red | Sigue autorizando offline dentro de `exp`; sin red no hay renovación |
| CT-LS-6 | Licencia revocada en el servidor; fecha aún vigente | Primera reconexión | `403 licencia_revocada` firmado; el cliente borra la autorización local y rechaza `rev_epoch` menor |
| CT-LS-7 | Solo pase de día o días de referido | Se pide licencia | `lease.fuente ≠ suscripcion`, `generacion_offline = false`, `exp <= iat + 48 h` (proyección: `tipo = corto`, `alcance` sin `generar_offline`) |
| CT-LS-8 | Vectores de C1b | Se altera método, destino, cuerpo, operación o vigencia | Cada alteración invalida la prueba de posesión; mensajes de una clave no valen para la otra |
| CT-LS-9 | Anual pagado | Se emite lease | `exp <= iat + 35 d` |

## Telemetría de integridad (H-06)

| ID | Given | When | Then |
|---|---|---|---|
| CT-TM-1 | Observación con `expira_en` pasada y TTL aún sin purgar | `leer_integridad` | `desconocido` (el vencimiento se aplica en lectura) |
| CT-TM-2 | Instalación sin observación | Se lee | `desconocido`, nunca `fallo` |
| CT-TM-3 | Vectores de máscara v1 | Se codifica/decodifica cada bit 0..5 | Posiciones fijas y `mascara <= 63`; versión distinta se rechaza |
| CT-TM-4 | Máscara declarada por el cliente con bits en 1 | Se evalúa una baja | Una afirmación del cliente sola no basta; evidencia del servidor (`origen = servidor`) sí cuenta como señal |
| CT-TM-5 | Campo vencido en `instalaciones` | Corre el job diario | `$unset` del campo; `integridad_obs` purgada por TTL a los 90 d |
| CT-TM-6 | Build y hash presentes en el manifiesto firmado con minisign | Se registra | `unsigned_build = 0`; un build fuera del manifiesto activa el bit 5 |

## Vinculación y referidos (H-07)

| ID | Given | When | Then |
|---|---|---|---|
| CT-VN-1 | Dos canjes concurrentes del mismo `code` | Se ejecutan | Uno crea el vínculo; el segundo recibe `codigo_invalido` y revoca el vínculo (replay) |
| CT-VN-2 | Instalación con canje F; la cuenta sin canje F | Se vincula; luego la cuenta intenta canjear otro F | Canje heredado; el segundo F se rechaza |
| CT-VN-3 | Instalación con pase y 2 videos extra pendientes | Se vincula, se desvincula y se vincula a otra cuenta | Migran una sola vez; la segunda cuenta no recibe nada |
| CT-VN-4 | Instalación con 2 videos hoy; cuenta con 1 | Se vincula | `cuotas_dia(cuenta, hoy).videos = 3`; el límite de 4 deja 1 |
| CT-VN-5 | Instalación con ticket `activado` | Se vincula | El ticket sigue válido y cierra contra su fuente original |
| CT-VN-6 | Código de referido de la instalación | Se vincula y alguien lo canjea | Se atribuye al código de la cuenta (`redirige_a`) |
| CT-VN-7 | Invitado solo con recibos offline y sin ticket completado | Se evalúa elegibilidad | No es elegible; con un ticket `completado` en servidor, sí |
| CT-VN-8 | Invitado y referente con el mismo hash de IP en la misma semana | Se evalúa | El invitado conserva su premio; el aporte queda `en_revision` y `/v1/referidos/estado` lo informa |
| CT-VN-9 | Instalación vinculada a la cuenta A | Se intenta vincular a B sin desvincular | 409; sin cambios |

## Alta, eliminación y constancia (H-08)

| ID | Given | When | Then |
|---|---|---|---|
| CT-AC-1 | Alta con caída tras confirmar | Se reintenta con el mismo `install_id` y clave | 200 `creada = false`, misma licencia, un solo juego de aceptaciones |
| CT-AC-2 | `install_id` existente | Alta con otra clave pública | 409 `clave_discordante` |
| CT-AC-3 | Instalación eliminada | Alta con el mismo `install_id` | 410 `instalacion_eliminada`; la identidad no se revive |
| CT-AC-4 | Instalación con ticket abierto | Se elimina | Ticket `anulado` sin reposición; recibo firmado devuelto; lápida escrita |
| CT-AC-5 | Instalación eliminada | Se pide constancia con el token, y otra vez con la clave anterior | Ambas vías devuelven las filas y el hash de cadena; una clave distinta falla |
| CT-AC-6 | 5 altas nuevas del mismo hash en el día UTC | Una 6.ª alta nueva y un reintento idempotente de la 1.ª | La 6.ª 429; el reintento 200 sin contar |
| CT-AC-7 | Falta `mayoria_edad` o una versión vigente | Alta | 422 `aceptaciones_faltantes`; no se crea instalación ni licencia |
| CT-AC-8 | Fila de aceptación de instalación | Se inspecciona | Sin IP; cadena `hash_prev`/`hash` íntegra |

## Login uniforme (H-09)

| ID | Given | When | Then |
|---|---|---|---|
| CT-LG-1 | Cuenta existente, inexistente y bloqueada | `login/paso1` | Mismo estado, cuerpo (forma), cabeceras y estructura de `desafio_id` |
| CT-LG-2 | Las tres variantes | 1000 peticiones | Distribuciones de latencia indistinguibles (diferencia de medianas < piso de latencia) |
| CT-LG-3 | Una red supera su límite | Peticiones siguientes | `429` con `Retry-After`, evaluado antes de consultar cuentas; el 429 no depende de la cuenta |
| CT-LG-4 | Límites por cuenta agotados y reinicio del servicio | Se vuelve a intentar | Los límites persisten (`senales_tmp`); la respuesta sigue uniforme |
| CT-LG-5 | Administrador | Opera `/v1/admin/*` | Se exige el factor independiente (ADM-05); sin él, 401 |
| CT-LG-6 | Cambio de contraseña | Se confirma | Todas las sesiones web y todos los vínculos de la app quedan revocados |
| CT-LG-7 | Fallos repetidos de una cuenta desde pares distintos | Se evalúa CAPTCHA | La decisión depende solo de contadores de red o modo global, no de la cuenta |
| CT-LG-8 | Alta anónima y login web | Se comparan los contratos | Alta anónima autentica posesión de clave y no requiere cuenta; no comparte endpoint ni límites con el login |

## MCP (H-13)

| ID | Given | When | Then |
|---|---|---|---|
| CT-MCP-1 | Tokens `read`, `write`, `cost` y stdio con `--scope` | Se llama cada una de las 24 herramientas | La matriz 24×3 respeta la tabla de CLOUD-C1 §H-13 |
| CT-MCP-2 | Aprobación generada para `delete_project(P1)` | Se usa para `delete_project(P2)`, con otro principal o vencida | Rechazada: principal, acción, ámbito, `accion_hash` y vencimiento deben coincidir |
| CT-MCP-3 | Una aprobación válida | 16 solicitudes concurrentes | Solo una confirma; las demás fallan |
| CT-MCP-4 | Aprobación válida | Cambia un argumento | `accion_hash` distinto; invalidada |
| CT-MCP-5 | Sin canal de aprobación disponible | Acción destructiva | Rechazada; nunca se acepta texto del modelo como aprobación |
| CT-MCP-6 | `structuredContent` que valida contra el esquema y contiene una orden | El LLM lo lee | Se trata como dato; no concede datos, ámbitos ni aprobaciones |
| CT-MCP-7 | Sesión stdio de ámbito `cost` | Se invoca una herramienta sobre un proyecto ajeno | Rechazada por validar identidad y objeto, aunque el ámbito alcance |

## Consentimiento, importe y aviso (H-14)

| ID | Given | When | Then |
|---|---|---|---|
| CT-CO-1 | Sin alguna casilla obligatoria | `POST /v1/suscripciones/checkout` | 422; no se crea sesión ni intento |
| CT-CO-2 | Aceptaciones completas | Se crea el Checkout | Filas `aceptaciones` con `ctx.intento_id`; `renovacion_automatica.ctx` con oferta, importe, moneda, periodicidad, fechas y descriptor |
| CT-CO-3 | Importe cobrado distinto del visible | Llega `invoice.paid` | `discrepancia_importe = true`, alerta; se ofrece la ruta `legal` |
| CT-CO-4 | Pago confirmado | `GET /v1/suscripciones/confirmacion/{intento}` y correo | Importe final, impuestos y descuento; firma verificable; fila `pago_confirmado` |
| CT-CO-5 | Suscripción mensual y otra anual | Corre el programador | Aviso a −7 d y −30 d con monto, moneda y versión; `proximo_aviso` y filas de entrega |
| CT-CO-6 | El aviso rebota antes del plazo | Llega la fecha de renovación | `renovacion_diferida = true` y `pause_collection` hasta entregar o mostrar el aviso |
| CT-CO-7 | Documento `privacidad` | Se muestra el checkout | Informativo, sin casilla; se registra como `informativo` |

## Reembolsos (H-15)

| ID | Given | When | Then |
|---|---|---|---|
| CT-RF-1 | Primer cobro de hace 3 días, sin reembolso previo con esa huella | `garantia_7d` | Aprobada automática, total, extintiva; una segunda con la misma huella se rechaza |
| CT-RF-2 | Anual a día 15 | `discrecional_anual` | Queda `solicitado`; una persona decide; monto = prorrata − comisión |
| CT-RF-3 | Política por defecto | `renovacion_olvidada_anual` | Rechazada: ruta deshabilitada |
| CT-RF-4 | Cuenta de menor | `menor` | Suspende cobros futuros y reembolsa al pagador por el medio original; prevalece sobre la escala de piratería; sin nota de sanción |
| CT-RF-5 | Cierre de cuenta | Se ejecuta la saga | Cancela la suscripción antes de borrar, reembolsa, conserva solo `reembolsos` con `retener_hasta`, y reconcilia tras borrar |
| CT-RF-6 | Cuenta sin correo accesible | Reembolso por factura | Se resuelve por factura/cargo |
| CT-RF-7 | Cliente con huella ya usada en garantía | Reclamo `legal` por cobro duplicado | Procede: el remedio legal no depende de la huella ni de la oferta voluntaria |
| CT-RF-8 | Reembolso exitoso | Se registra | `comision_retenida_minor` guardada; el neto la refleja |

## Proveedor (H-16)

| ID | Given | When | Then |
|---|---|---|---|
| CT-PV-1 | Capacidades `micropagos`, `recurrencia`, `reembolso`, `divisa` | Se consulta el proveedor | Una oferta que exija una capacidad ausente no se publica |
| CT-PV-2 | Métodos habilitados | Se crea el Checkout | Solo `card` y `paypal` (DD-16); OXXO no aparece |
| CT-PV-3 | PayPal sin `webhook_id` live configurado o con `x-habilitado = false` | Llega `POST /v1/webhooks/paypal` o se pide `proveedor = paypal` | Webhook rechazado/ignorado y oferta PayPal no publicada; no se crea ninguna suscripción |

## PayPal Subscriptions (H-20, DD-16)

Se ejecutan con el **adaptador falso** de `PaymentProvider` (siempre) y, los marcados (S), también con el **sandbox de PayPal** (cuenta Business de prueba y cuenta personal de prueba; la firma real solo se prueba con transacciones sandbox, no con el simulador).

| ID | Given | When | Then |
|---|---|---|---|
| CT-PP-1 (S) | Cuenta sin suscripción, intento creado con `proveedor = paypal` | El usuario aprueba en PayPal; llegan `BILLING.SUBSCRIPTION.ACTIVATED` y `PAYMENT.SALE.COMPLETED` | La suscripción pasa `incomplete` → `active`, la factura queda `pagada`, el intento `confirmado` solo por webhook o reconciliación, `derechos(v+1)` premium; la app consulta y renueva la licencia; no se guarda correo ni nombre del pagador |
| CT-PP-2 | El navegador vuelve a `/v1/suscripciones/paypal/retorno` antes del webhook | Se abre la página de retorno (también con `subscription_id` falso) | 303 a la página de estado; el intento sigue `pagado_pendiente_webhook` o `en_navegador`; **ningún derecho**; un `subscription_id` distinto del guardado se ignora |
| CT-PP-3 | El usuario cierra PayPal sin aprobar | Vuelve por `/cancelacion` o caduca | Intento `cancelado`/`expirado`, suscripción `APPROVAL_PENDING` sin cobro, licencia sin cambios |
| CT-PP-4 (S) | Un evento firmado ya aplicado | PayPal lo reentrega (mismo `id`) | 2xx sin segundo efecto; `derechos.version` no cambia |
| CT-PP-5 | `PAYMENT.SALE.COMPLETED` llega antes que `BILLING.SUBSCRIPTION.ACTIVATED` y después de `BILLING.SUBSCRIPTION.CANCELLED` | Se procesan en ese orden | Mismo estado final que el orden natural: el trabajador relee; el periodo pagado se respeta y la cancelación impide renovaciones |
| CT-PP-6 | Firma inválida, `webhook_id` ajeno o `verification_status = FAILURE` | Llega un webhook | 400 sin detalle y sin documento; si la llamada de verificación a PayPal falla, 503 (PayPal reintenta) y no se persiste como verificado |
| CT-PP-7 | Renovación con `BILLING.SUBSCRIPTION.PAYMENT.FAILED` | Llega el evento y luego un `PAYMENT.SALE.COMPLETED` del reintento | `past_due` con una sola gracia de 3 días; al pagarse vuelve a `active`; sin factura pagada no hay fuente |
| CT-PP-8 | Fallos repetidos hasta el umbral | Llega `BILLING.SUBSCRIPTION.SUSPENDED` | `unpaid`: acceso hasta el fin del periodo ya pagado; aviso al usuario; recuperar exige nueva suscripción o reactivar según el panel |
| CT-PP-9 | Suscripción activa | El usuario cancela en la web | La API de PayPal cancela; `CANCELLED` → `canceled` con `cancel_at_period_end = true`; premium hasta `periodo_actual_fin`; no hay más cobros |
| CT-PP-10 (S) | Primer cobro de hace 3 días | Reembolso `garantia_7d` total | `POST /v2/payments/captures/{id}/refund` con `PayPal-Request-Id` = `idem`; `PAYMENT.SALE.REFUNDED` converge con la fila (`refund_ref` único por proveedor); `extingue_derecho`, revocación de licencias; segunda garantía con el mismo `huella_pagador_hmac` rechazada |
| CT-PP-11 | Reembolso parcial (compensación de cupón o falla) | Se reembolsa una parte | Fila `reembolsos` con `extingue_derecho = false`; el derecho no cambia (P4); no se puede reembolsar más que lo cobrado |
| CT-PP-12 | `CUSTOMER.DISPUTE.CREATED` sobre un cobro | Se abre, se envía evidencia y se resuelve | `advertencia`/`abierta` (fuente de esa factura suspendida, reembolso del mismo cargo 409), luego `ganada` restaura o `perdida` revoca y suma señal `pago`; una disputa no es acusación de piratería |
| CT-PP-13 | Cuenta con suscripción de Stripe activa | Elige «Pagar con PayPal» | 409 `suscripcion_activa` y oferta de cambio: se cancela la de Stripe al fin del periodo, se confirma con el proveedor y solo entonces se crea la sucesora PayPal con `sucede_a` e inicio en `periodo_fin`; nunca hay dos cobros en el mismo periodo |
| CT-PP-14 | Doble clic o dos pestañas, una con Stripe y otra con PayPal | Se crean los dos intentos a la vez | Solo uno reserva el intento (índice único parcial); el otro 409 `intento_en_curso`; `{proveedor, evento_id}` y `{proveedor, factura_ref}` impiden duplicados entre proveedores |
| CT-PP-15 | Pérdida de webhooks durante 2 días | Corre la reconciliación completa | Lista suscripciones, transacciones, reembolsos y disputas de PayPal, y reenvía eventos perdidos; el estado converge; una suscripción sin `proveedor_ref` se enlaza por `custom_id` |
| CT-PP-16 | Cupón de referido 30 % de un premium con PayPal | Llega el siguiente cobro | Se concede `dias_credito` (≈ 9 días en mensual) como fuente `dias_referido`; no se altera el precio de PayPal; un solo cupón pendiente (30 y 40 no se apilan) |

## Integración (H-17, H-12)

| ID | Given | When | Then |
|---|---|---|---|
| CT-IN-1 | Servicio arrancado de forma integrada (X1+X8+X2+C6) | Alta → licencia → vinculación → pago de prueba → ticket → activación → cierre | El recorrido completo funciona; pago, reembolso y canje se prueban por separado |
| CT-IN-2 | OpenAPI | Se recorren las 61 operaciones | Todas tienen `x-owner`, `x-rate-limit` y respuestas de error `problem+json` |
| CT-IN-3 | Sin firma de código (DD-14) | Se abre un Checkout de prueba | El cobro no consulta ningún estado de firma; la integridad se evalúa por `build_id`, SHA-256 y minisign |

## Créditos web (H-18)

| ID | Given | When | Then |
|---|---|---|---|
| CT-CR-1 | Pesos low/medium/high | Se emiten tickets web | Reserva 2/3/4 semicréditos; `GET /v1/creditos/estado` los muestra como 1/1.5/2 |
| CT-CR-2 | Premium web con 80 semicréditos | Cualquier mezcla de esfuerzos | El consumo máximo es 80 (40 créditos); el 41.º crédito → 403 `creditos_agotados` |
| CT-CR-3 | Ticket web que expira sin activar | Se repone | Una vez, en la misma ventana; fuera de ella, no |
| CT-CR-4 | Ventanas de 30 y 31 días | Se compara el tope | Idéntico (tope en créditos, no en videos) |
| CT-CR-5 | Premium local | Genera 50 videos | `creditos` sin cambios; ningún rechazo por cuota (DD-12) |

## UTC (H-19)

| ID | Given | When | Then |
|---|---|---|---|
| CT-UT-1 | Pase activado para el día D | Llegan las 00:00 UTC de D+1 | Vence; el cálculo no usa zona |
| CT-UT-2 | 10 canjes elegibles contados en el mes UTC | Cambia el mes UTC | El tope se reinicia a las 00:00 UTC del día 1 |
| CT-UT-3 | Usuario en UTC−6 | Se muestra el reinicio | La UI convierte; el servidor sigue en UTC |
| CT-UT-4 | Fase W habilitada; gratis con 3 videos locales | Pide 1 video web, luego otro | El primero pasa (total 4); el segundo se rechaza: el web es subconjunto del total |
| CT-UT-5 | Documentación de reglas | Se revisa propiedad | Q-10 → X1; Q-11 → C1/C4b/C5; Q-01..Q-09 → C2 |

## Restauración (H-11)

| ID | Given | When | Then |
|---|---|---|---|
| CT-RS-1 | Backup de ayer, y revocaciones/lápidas/reembolsos posteriores en el journal | Se restaura en aislado | Se reaplican; ninguna cuenta ni licencia revocada reaparece activa |
| CT-RS-2 | Servicio recién restaurado | Se piden tickets/leases antes de reconciliar | Rechazados (`modo_restauracion`); al terminar la reconciliación completa y publicar `rev_epoch = max + 1` se reabre |
