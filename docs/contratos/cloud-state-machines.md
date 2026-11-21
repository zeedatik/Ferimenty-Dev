# Máquinas de estado de Cloud (CLOUD_CONTRACT_VERSION = 1)

Complementa [`CLOUD-C1.md`](CLOUD-C1.md). Cada transición se ejecuta como actualización **condicional** sobre el estado de origen (compare-and-set) y, si toca más de un documento, dentro de una transacción de Mongo. Los estados y sus enums son los de [`cloud-mongo-schemas/`](cloud-mongo-schemas/). Tiempo: UTC del servidor.

## 1. Webhook durable

```mermaid
stateDiagram-v2
  [*] --> pendiente: firma valida y evento persistido (majority, j)
  pendiente --> en_proceso: trabajador reclama (lease 60 s)
  en_proceso --> aplicado: transaccion aplica efecto y marca aplicado
  en_proceso --> pendiente: error transitorio (backoff)
  en_proceso --> pendiente: lease vencido (otro trabajador reclama)
  en_proceso --> fallido: 8 intentos agotados (alerta)
  pendiente --> descartado: tipo irrelevante
  fallido --> pendiente: reencolar (admin o reconciliacion)
  aplicado --> [*]
  descartado --> [*]
```

| De | A | Disparador | Guarda | Efecto |
|---|---|---|---|---|
| (nada) | pendiente | `POST /v1/webhooks/stripe` | firma y tolerancia válidas; único `{proveedor, evento_id}` | Inserta; solo después responde 2xx. Si ya existía: no duplica; si estaba `pendiente`/`en_proceso` vencido, lo deja reclamable |
| pendiente | en_proceso | Trabajador | `siguiente_intento_en <= ahora` | `lease_hasta = ahora + 60 s`, `worker_id`, `intentos + 1` |
| en_proceso | aplicado | Trabajador | `worker_id` y lease vigentes | **Una transacción**: relee el objeto al proveedor, escribe suscripción/factura/reembolso/disputa, ejecuta `f`, guarda `derechos(v+1)`, programa `efectos[]`, marca `aplicado`, fija `purgar_en` |
| en_proceso | pendiente | Error transitorio o lease vencido | `intentos < 8` | Backoff 30 s, 2 min, 10 min, 30 min, 2 h, 6 h, 12 h, 24 h |
| en_proceso | fallido | 8.º fallo | - | `alerta_emitida = true`; alerta a operaciones |
| fallido | pendiente | `/v1/admin/eventos/{id}/reencolar` o reconciliación | motivo registrado | `intentos = 0` |
| pendiente | descartado | Trabajador | tipo no relevante | `resultado = ignorado_tipo` |

Invariantes: (1) responder 2xx implica evento durable; (2) `aplicado` y los cambios de negocio ocurren en la misma transacción; (3) dos eventos con la misma `clave_economica` producen un solo efecto; (4) los efectos externos usan `idem_ext` y se ejecutan desde el outbox `efectos[]` (`pendiente → hecho | fallido`, reintento propio).

## 2. Suscripción y derechos

El estado del proveedor **no** es el derecho. El derecho se recalcula con `f` ([CLOUD-C1 §4](CLOUD-C1.md#4-derechos-derechos--festado-h-02)).

```mermaid
stateDiagram-v2
  [*] --> incomplete: Checkout creado
  incomplete --> active: invoice.paid (primera factura)
  incomplete --> incomplete_expired: 23 h sin pago
  active --> past_due: pago de renovacion falla
  past_due --> active: se paga la factura
  past_due --> unpaid: reintentos agotados
  active --> canceled: baja al fin del periodo o inmediata
  past_due --> canceled
  unpaid --> canceled
  canceled --> [*]
```

| Estado proveedor | Factura del periodo | Fuente `suscripcion_pagada` | Premium |
|---|---|---|---|
| `incomplete` | `abierta` | no existe (P5) | no |
| `active` | `pagada` | `[inicio, fin]`, gracia 3 d | sí hasta `fin + 3 d` solo para lease; UI hasta `fin` |
| `active` | `abierta` (renovación sin pagar aún) | la del último periodo pagado | hasta su `fin` |
| `past_due` | `abierta` | la del último periodo pagado, **una** gracia | hasta `fin + 3 d` |
| `unpaid` / `canceled` | cualquiera | hasta el fin del periodo pagado (o `derecho_termina_en` si hubo reembolso extintivo) | hasta entonces |
| cualquiera | disputa abierta | `suspendida` (solo esa factura) | no por esa fuente |
| cualquiera | reembolso extintivo `aprobado`/`pendiente_proveedor`/`exitoso` | termina en `derecho_termina_en` | no desde entonces |

Transiciones de `derechos.version`: se incrementa solo cuando `entrada_hash` cambia; el trabajador es el único escritor.

## 3. Ticket

```mermaid
stateDiagram-v2
  [*] --> emitido: POST /v1/tickets (transaccion ledger+reserva+bono)
  emitido --> activado: activar dentro de 15 min (exp_activacion)
  emitido --> expirado_sin_activar: 15 min sin activar (repone una vez)
  activado --> completado: completar dentro de 12 h (cierre_hasta)
  activado --> anulado: fallo verificable (max 2/dia) (repone una vez)
  activado --> expirado_activado: 12 h sin cierre (consume)
  emitido --> anulado: instalacion eliminada o cuenta revocada (sin reponer)
  activado --> anulado: instalacion eliminada o cuenta revocada (sin reponer)
  completado --> [*]
  anulado --> [*]
  expirado_sin_activar --> [*]
  expirado_activado --> [*]
```

| De | A | Disparador | Guarda (condicional) | Efecto en ledger / fuente |
|---|---|---|---|---|
| (nada) | emitido | Emitir | `idem` nuevo; cupo/bono/crédito disponible; ningún video activo en el dispositivo | `ticket_emitido`, descuento en la fuente, reserva |
| emitido | activado | Activar | `exp_activacion > ahora` | `ticket_activado`; guarda `respuesta_activacion_sellada`, `cierre_hasta = ahora + 12 h` |
| emitido | emitido | Activar (misma operación) | misma `operacion_activar_id` | Devuelve la misma respuesta; sin transición |
| activado | activado | Activar (otra operación) | distinta `operacion_activar_id` | 409 `ticket_ya_activado` |
| emitido | expirado_sin_activar | Barrido o acceso | `exp_activacion <= ahora` | `ticket_repuesto` (único por `repone_asiento_id`) en la fuente y periodo **originales**; bono caducado no repone |
| activado | completado | Completar | `cierre_hasta > ahora`; huella válida | `ticket_completado`; fija `purgar_en` |
| activado | anulado | Anular | diagnóstico firmado verificable; < 2 anulaciones ese día UTC | `ticket_anulado` + `ticket_repuesto` (una vez) |
| activado | expirado_activado | Barrido o acceso | `cierre_hasta <= ahora` | `ticket_expirado`; consume la reserva |
| emitido/activado | anulado | Eliminar instalación / revocar cuenta | - | `ticket_anulado` sin reposición |
| terminal | terminal | Cualquier reintento | misma operación de cierre | Devuelve el resultado ya fijado; **un solo resultado terminal** |

`purgar_en` (TTL) se escribe únicamente en la transición a terminal (+35 d).

## 4. Canje de referido

```mermaid
stateDiagram-v2
  [*] --> registrado: canje (premio al invitado)
  registrado --> elegible: 24 h y ticket completado en servidor y sin coincidencias
  registrado --> en_revision: hash de IP compartido u otra senal
  en_revision --> elegible: revision resuelve a favor
  en_revision --> rechazado: revision confirma abuso
  registrado --> rechazado: mismo dispositivo o mismo pago
  elegible --> contado: suma al ciclo del dueno (tope mensual UTC)
  contado --> [*]
  rechazado --> [*]
```

| De | A | Guarda | Efecto |
|---|---|---|---|
| (nada) | registrado | Un canje por tipo y sujeto (índices `{invitado_tipo, invitado_id, tipo}` y `{invitado_cuenta_id, tipo}`); plazo de 14 días; código activo | Recompensa del invitado inmediata (`videos_extra` o `dias_premium`) |
| registrado | elegible | `ticket_prueba_id` de un ticket `completado` en servidor; ≥ 24 h; distinto dispositivo y tarjeta | `elegible_en` |
| registrado | en_revision | Hash de IP igual en la misma semana | `motivo_no_cuenta = hash_compartido`; el invitado conserva su premio; `avisos` en `/v1/referidos/estado` |
| elegible | contado | Tope de 10 canjes elegibles por dueño y mes UTC; 2 elegibles por hash de IP en 7 días | `ciclo`; al 5.º canje se crea `cupon` 30 % |
| cualquiera | (fusión) | Vinculación instalación → cuenta | `fusion = heredado_a_cuenta` o `conflicto_cuenta_ya_tiene`; no se repite el canje |

Cupón: `pendiente → aplicado | caducado | revocado`; al suscribirse un canjeador (cobro real, sin devolución a 14 días, otra tarjeta) y ≥ 3 días antes de la factura, `porcentaje: 30 → 40` (nunca apilados; índice único parcial `{dueno_id}` en `pendiente`).

## 5. Enlace de la app (PKCE + loopback, código de dispositivo)

```mermaid
stateDiagram-v2
  [*] --> pendiente: POST /v1/app/autorizaciones (10 min)
  pendiente --> aprobada: usuario aprueba en la web (code 60 s)
  pendiente --> rechazada: usuario rechaza
  pendiente --> expirada: 10 min
  aprobada --> canjeada: POST /v1/app/token (PKCE, firma, un uso)
  aprobada --> expirada: code 60 s sin canje
  canjeada --> [*]
  rechazada --> [*]
  expirada --> [*]
```

| De | A | Guarda | Efecto |
|---|---|---|---|
| (nada) | pendiente | Firma del dispositivo; `S256`; puerto 49152-65535 | Registra solicitud; devuelve `req_id` sin URL |
| pendiente | aprobada | Sesión web con A2F; < 3 dispositivos activos; `req_id` vigente | Genera `code_hash` (60 s); 303 a `http://127.0.0.1:<puerto>/callback?code&state` |
| aprobada | canjeada | `code` sin usar; `code_verifier` coincide; `install_id` y clave coinciden; ≤ 5 fallos por `req_id` | **Transacción de fusión (H-07)**; crea `vinculos_app`, tokens, licencia |
| canjeada | (replay) | Segundo canje del mismo `code` | Rechazo uniforme `codigo_invalido`; **revoca el vínculo** creado; alerta |

Vínculo (`vinculos_app`): `activo → revocado | reuso_detectado`. Rotación del token de actualización en cada uso; presentar uno rotado → toda la familia a `reuso_detectado`. Caducidad: 60 días sin uso o 180 absolutos.

Código de dispositivo (RFC 8628): `pendiente → aprobada → canjeada`, o `pendiente → invalidada` (5 intentos del `user_code`) o `expirada` (600 s). La app consulta cada ≥ 5 s; `slow_down` suma 5 s; respuestas 400 con `authorization_pending|slow_down|expired_token|access_denied`.

Intento de pago (`intentos_pago`): `creado → en_navegador → pagado_pendiente_webhook → confirmado`; salidas `cancelado`, `expirado`, `fallido`. Solo el webhook o la reconciliación llevan a `confirmado`.

## 6. Reembolso y disputa

```mermaid
stateDiagram-v2
  [*] --> solicitado
  solicitado --> rechazado: no elegible o decision humana
  solicitado --> aprobado: elegible (automatico) o aprobacion humana
  aprobado --> pendiente_proveedor: peticion enviada con idempotency key
  pendiente_proveedor --> exitoso: refund succeeded (webhook o reconciliacion)
  pendiente_proveedor --> fallido: refund failed
  aprobado --> cancelado: cancelacion antes de enviar
  fallido --> pendiente_proveedor: reintento
  exitoso --> [*]
  rechazado --> [*]
  cancelado --> [*]
```

| De | A | Guarda | Efecto en derechos |
|---|---|---|---|
| solicitado | aprobado | Ruta elegible; cargo sin disputa abierta (si no, 409); `idem` único | Si `extingue_derecho`: `derecho_termina_en = ahora`; revoca `did`/`jti` de esa fuente (`revocaciones`) |
| aprobado | pendiente_proveedor | Outbox `stripe_reembolso` con `idem_ext` | - |
| pendiente_proveedor | exitoso | Proveedor confirma | Registra `comision_retenida_minor`; sin más cambios |
| pendiente_proveedor | fallido | Proveedor falla | **El acceso no se restablece**; alerta y tarea humana |
| fallido | pendiente_proveedor | Reintento o reconciliación | - |

```mermaid
stateDiagram-v2
  [*] --> abierta: charge.dispute.created
  abierta --> evidencia_enviada: se envia evidencia
  abierta --> ganada: cierre a favor
  evidencia_enviada --> ganada
  abierta --> perdida: cierre en contra
  evidencia_enviada --> perdida
  abierta --> retirada: el cliente retira
  abierta --> advertencia: aviso temprano
  advertencia --> abierta: se convierte en disputa
  ganada --> [*]
  perdida --> [*]
  retirada --> [*]
```

| Estado de la disputa | `efecto_aplicado` | Derechos |
|---|---|---|
| `abierta` / `evidencia_enviada` | `suspendida` | La fuente de **esa factura** se suspende; no se renueva el lease; se bloquea un reembolso del mismo cargo |
| `ganada` / `retirada` | `restaurada` | `f` vuelve a producir la fuente; `revocaciones.accion = levantar`; licencias nuevas |
| `perdida` | `revocada` | Igual que reembolso extintivo; señal `pago` para `bajas` |
| `advertencia` | `ninguno` | Sin cambio; monitoreo |

Precedencia global: **disputa > reembolso > renovación**; baja nivel 3, cuenta cerrada o menor prevalecen sobre las tres ([CLOUD-C1 §4.2](CLOUD-C1.md#42-reglas-y-precedencia-de-mayor-a-menor)).

## 7. PayPal Subscriptions: mapeo al estado de dominio

Un solo estado de dominio (§2, §6): lo que difiere es la **traducción** del proveedor. El trabajador no aplica el evento: **relee** `GET /v1/billing/subscriptions/{id}` y `GET .../transactions?start_time&end_time` y recalcula (convergente). `estado_proveedor_raw` guarda el estado original.

| PayPal (estado de la suscripción) | `estado_proveedor` de dominio | Notas |
|---|---|---|
| `APPROVAL_PENDING` | `incomplete` | Creada por API, sin aprobar. Caduca con el intento (`incomplete_expired`) |
| `APPROVED` | `incomplete` | Aprobada, aún sin primer cobro: **no da derechos** |
| `ACTIVE` | `active` | Derechos solo con una transacción cobrada del periodo (P5) |
| `ACTIVE` + `last_failed_payment` | `past_due` | Gracia única de 3 días (P6) |
| `SUSPENDED` con fallo de cobro | `unpaid` | Por umbral `payment_failure_threshold`; hasta el fin del periodo ya pagado |
| `SUSPENDED` sin fallo | `paused` | Pausa propia (aviso rebotado, PD-11) |
| `CANCELLED` | `canceled` | Irreversible; `cancel_at_period_end = true`; acceso hasta `periodo_actual_fin` |
| `EXPIRED` | `canceled` | Terminó `total_cycles` |

| Evento de PayPal | Qué relee y qué escribe | `clave_economica` |
|---|---|---|
| `BILLING.SUBSCRIPTION.CREATED` | Suscripción; crea/actualiza fila `incomplete` | `paypal:sub:<id>:created` |
| `BILLING.SUBSCRIPTION.ACTIVATED` | Suscripción y transacciones; intento a `pagado_pendiente_webhook` si aún no hay cobro | `paypal:sub:<id>:activated` |
| `BILLING.SUBSCRIPTION.UPDATED` | Suscripción (plan, precio) | `paypal:sub:<id>:updated:<update_time>` |
| `BILLING.SUBSCRIPTION.SUSPENDED` / `CANCELLED` / `EXPIRED` | Suscripción; cierra estados según la tabla | `paypal:sub:<id>:<estado>` |
| `BILLING.SUBSCRIPTION.PAYMENT.FAILED` | Suscripción (`last_failed_payment`) → `past_due`; aviso | `paypal:sub:<id>:failed:<time>` |
| `PAYMENT.SALE.COMPLETED` | Transacción (`resource.id`, `billing_agreement_id`) → `facturas.estado = pagada`, fuente `[inicio, fin]`; primer cobro confirma el intento | `paypal:sale:<id>:completed` |
| `PAYMENT.SALE.PENDING` / `DENIED` | Transacción; no `pagada` (P5) | `paypal:sale:<id>:<estado>` |
| `PAYMENT.SALE.REFUNDED` | Reembolso por su id → `reembolsos`; el reembolso iniciado por Ferimenty y el hecho en el panel convergen por `refund_ref` | `paypal:sale:<id>:refund:<refund_id>` |
| `PAYMENT.SALE.REVERSED` | Equivale a contracargo ganado por el comprador: disputa `perdida`/reembolso extintivo del cargo (P3) | `paypal:sale:<id>:reversed` |
| `CUSTOMER.DISPUTE.CREATED` / `UPDATED` / `RESOLVED` | `GET /v1/customer/disputes/{id}` → `disputas` | `paypal:dispute:<id>` (+ estado) |

**Disputas.** INQUIRY → `advertencia` (sin efecto); claim/CHARGEBACK que exige respuesta → `abierta` (P2, suspende la fuente de **esa** factura); respuesta del vendedor enviada → `evidencia_enviada`; `RESOLVED_SELLER_FAVOUR` → `ganada`; `RESOLVED_BUYER_FAVOUR` o `RESOLVED_WITH_PAYOUT` → `perdida`; `CANCELED_BY_BUYER` → `retirada` [D, por confirmar con casos reales: solo se verificó el listado de etapas].

**Precedencia entre proveedores.** Es la global de [CLOUD-C1 §4.2](CLOUD-C1.md#42-reglas-y-precedencia-de-mayor-a-menor): disputa > reembolso > renovación, sea cual sea el proveedor; cada hecho se imputa a **su** factura. Una cuenta con Stripe y PayPal (solo posible como cambio con sucesora) suma las fuentes `suscripcion_pagada` de ambas por periodo; un reembolso o disputa de una no toca la otra.

**Orden y duplicados.** El orden de llegada no importa (se relee); un evento repetido se detecta por `{proveedor, evento_id}` y un hecho repetido con otro `evento_id` por `clave_economica`. Un evento con un `id` de suscripción desconocido se descarta tras verificar su firma y se registra; si el objeto existe en PayPal pero no en Mongo (p. ej. suscripción creada y el proceso murió antes de guardar `proveedor_ref`), la reconciliación la **enlaza por `custom_id = intento_id`**.

**Reconciliación completa de PayPal** (nocturna y a demanda): (1) todas las suscripciones propias no terminales y las terminadas en 60 días (`GET /v1/billing/subscriptions/{id}`); (2) para cada una, transacciones por rangos de fechas desde el último `sincronizado_en` (la API exige `start_time` y `end_time`); (3) reembolsos no terminales; (4) disputas abiertas; (5) eventos perdidos del panel (`GET /v1/notifications/webhooks-events`, reenvío con `POST .../resend`); (6) intentos `APPROVAL_PENDING` sin cerrar. Crea eventos `origen = reconciliacion` por el mismo camino.

**Cambio de proveedor o de plan.**

```mermaid
stateDiagram-v2
  [*] --> A_activa: suscripción vigente (Stripe o PayPal)
  A_activa --> A_cancelada_al_fin: el usuario elige otro proveedor o plan; el proveedor confirma la cancelación
  A_cancelada_al_fin --> B_incompleta: se crea la sucesora (sucede_a, inicio en periodo_fin)
  B_incompleta --> B_activa: aprobación y primer cobro confirmado por webhook
  A_cancelada_al_fin --> A_terminada: llega periodo_fin
  A_terminada --> [*]
  B_activa --> [*]
```

Garantías: la anterior se cancela **antes** de crear la sucesora (si la cancelación falla, no se crea); la sucesora no cobra antes de `periodo_fin`; el índice único deja una sola no terminal y sin cancelar por cuenta; el intento pagable es uno por cuenta (CT-WH-8).
