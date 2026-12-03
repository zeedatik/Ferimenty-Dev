# Índices, TTL y unicidad de Cloud (CLOUD_CONTRACT_VERSION = 1)

Fuente de verdad: [`indexes.json`](indexes.json) (generable a `createIndex`). Esta tabla es solo lectura humana. Los `$jsonSchema` están en [`schemas/`](schemas/) y se prueban con `python3 -I check_schemas.py`.

## Convenciones

- **TTL = `purgar_en`.** Todo índice TTL usa `expireAfterSeconds: 0` sobre `purgar_en`. En documentos efímeros se escribe al crear; en documentos de negocio (`tickets`, `eventos_webhook`, `recompensas`, `cupones`, `creditos`, `bajas`) **solo se escribe al pasar a estado terminal**, de modo que la purga física nunca precede a las transiciones de negocio (H-04). Un TTL purga con retraso (el monitor corre cada 60 s [PREVIO, no re-verificado hoy]); por eso la lectura de vigencia siempre compara fechas (`expira_en`), nunca confía en que el documento ya no exista (H-06).
- **Únicos parciales** solo con operadores admitidos por `partialFilterExpression`: igualdad, `$exists: true`, `$gt/$gte/$lt/$lte`, `$type`, `$and`, `$or`, `$in` [VERIFICADO mongodb.com/docs/manual/core/index-partial, 2026-11-20]. `$ne` y `$exists: false` no se usan. La versión mínima de Mongo que admite `$in` en filtros parciales **no se verificó** [ESTIMACIÓN: fijar Mongo >= 7.0, que ya exige 05 §0.2; si el planner no usa el índice, sustituir por un campo booleano marcador `abierto`].
- **Escrituras con `writeConcern: {w: "majority", j: true}`** en `eventos_webhook`, `ledger_uso`, `tickets`, `derechos`, `aceptaciones`. Mongo es replica set de un miembro (H-11): `majority` equivale a ese miembro, pero el contrato no cambia al pasar a tres.
- **Sin transacciones, no hay emisión de tickets.** `POST /v1/tickets`, el canje, la vinculación y el aplicar-evento exigen transacciones multi-documento.
- **Backups**: `integridad_obs` e `integridad_ultima` caducan a los 90 días; las copias deben rotar en <= 35 días o excluir esos campos (H-06) [D].

## `cuentas`

| Clave | Opciones | Nota |
|---|---|---|
| `{correo: 1}` | **único** |  |
| `{usuario: 1}` | **único** |  |
| `{stripe_customer_id: 1}` | **único** parcial `{"stripe_customer_id": {"$exists": true}}` |  |
| `{estado: 1, creado_en: -1}` | - |  |
| `{purgar_en: 1}` | TTL (0 s) | TTL de purga. Solo se fija en la saga de cierre (cerrada_en + plazo legal). |

## `instalaciones`

| Clave | Opciones | Nota |
|---|---|---|
| `{install_id: 1}` | **único** |  |
| `{clave_publica_hash: 1}` | **único** |  |
| `{cuenta_id: 1}` | parcial `{"cuenta_id": {"$type": "objectId"}}` |  |
| `{ultimo_uso_dia: 1}` | - | Barrido de 13 meses sin uso (borrado en cascada por job, no TTL) |
| `{purgar_en: 1}` | TTL (0 s) | TTL de purga. Solo filas `eliminada` en tránsito (24 h). |

## `vinculos_app`

| Clave | Opciones | Nota |
|---|---|---|
| `{refresh_hash: 1}` | **único** |  |
| `{install_id: 1}` | **único** parcial `{"estado": "activo"}` | Una instalación tiene a lo sumo un vínculo activo (H-07) |
| `{cuenta_id: 1, estado: 1}` | - |  |
| `{dispositivo_id: 1}` | **único** |  |
| `{purgar_en: 1}` | TTL (0 s) | TTL de purga. revocado_en + 30 d; expirado: expira_abs_en + 30 d. |

## `autorizaciones_app`

| Clave | Opciones | Nota |
|---|---|---|
| `{req_id_hash: 1}` | **único** |  |
| `{code_hash: 1}` | **único** parcial `{"code_hash": {"$exists": true}}` |  |
| `{install_id: 1, creado_en: -1}` | - |  |
| `{purgar_en: 1}` | TTL (0 s) | TTL de purga. Solicitud 10 min; el código vive 60 s (code_expira_en) y se purga con el documento. |

## `codigos_dispositivo`

| Clave | Opciones | Nota |
|---|---|---|
| `{device_code_hash: 1}` | **único** |  |
| `{user_code_hash: 1}` | **único** parcial `{"estado": "pendiente"}` |  |
| `{purgar_en: 1}` | TTL (0 s) | TTL de purga. 10 min. |

## `licencias`

| Clave | Opciones | Nota |
|---|---|---|
| `{jti: 1}` | **único** |  |
| `{sujeto_id: 1, dispositivo_id: 1, estado: 1}` | - |  |
| `{dispositivo_id: 1, iat: -1}` | - |  |
| `{purgar_en: 1}` | TTL (0 s) | TTL de purga. exp + 60 d. |

## `revocaciones`

| Clave | Opciones | Nota |
|---|---|---|
| `{rev_epoch: 1}` | - |  |
| `{tipo: 1, valor: 1, rev_epoch: -1}` | - |  |
| `{levanta_id: 1}` | **único** parcial `{"levanta_id": {"$exists": true}}` | Una revocación se levanta una sola vez |

## `lista_revocacion`

| Clave | Opciones | Nota |
|---|---|---|
| `{rev_epoch: 1}` | **único** |  |

## `tickets`

| Clave | Opciones | Nota |
|---|---|---|
| `{ticket_id: 1}` | **único** |  |
| `{sujeto_tipo: 1, sujeto_id: 1, operacion_emitir_id: 1}` | **único** |  |
| `{dispositivo_id: 1}` | **único** parcial `{"tipo": "video", "estado": {"$in": ["emitido", "activado"]}}` | Máximo un ticket de video activo por dispositivo (H-04) |
| `{sujeto_id: 1, proyecto_ref: 1}` | **único** parcial `{"tipo": "video", "estado": {"$in": ["emitido", "activado"]}}` | Un ticket vigente por proyecto (CA-1 A) |
| `{estado: 1, exp_activacion: 1}` | parcial `{"estado": "emitido"}` | Barrido de expiración sin activar |
| `{estado: 1, cierre_hasta: 1}` | parcial `{"estado": "activado"}` | Barrido de expiración tras activar |
| `{purgar_en: 1}` | TTL (0 s) | TTL de purga. purgar_en solo se escribe al pasar a estado terminal: terminal_en + 35 d. Ausente mientras emitido/activado. |

## `ledger_uso`

| Clave | Opciones | Nota |
|---|---|---|
| `{sujeto_tipo: 1, sujeto_id: 1, idem: 1}` | **único** |  |
| `{sujeto_id: 1, instante: -1}` | - |  |
| `{repone_asiento_id: 1}` | **único** parcial `{"repone_asiento_id": {"$exists": true}}` | Reposición como máximo una vez por asiento |
| `{ticket_id: 1}` | - |  |
| `{purgar_en: 1}` | TTL (0 s) | TTL de purga. 400 d desde instante. |

## `cuotas_dia`

| Clave | Opciones | Nota |
|---|---|---|
| `{sujeto_tipo: 1, sujeto_id: 1, dia_utc: 1}` | **único** |  |
| `{purgar_en: 1}` | TTL (0 s) | TTL de purga. 40 d. |

## `suscripciones`

| Clave | Opciones | Nota |
|---|---|---|
| `{cuenta_id: 1}` | **único** parcial `{"estado_proveedor": {"$in": ["incomplete", "trialing", "active", "past_due", "unpaid", "paused"]}, "cancel_at_period_end": false}` | Una suscripción no terminal y no marcada para cancelarse al fin del periodo por cuenta, cualquiera sea el proveedor (H-01, DD-16). La que ya está `cancel_at_period_end = true` no bloquea a su sucesora (cambio de proveedor o de plan sin hueco ni doble cobro) |
| `{proveedor: 1, stripe_subscription_id: 1}` | **único** parcial `{"stripe_subscription_id": {"$exists": true}}` |  |
| `{paypal_subscription_id: 1}` | **único** parcial `{"paypal_subscription_id": {"$exists": true}}` |  |
| `{huella_pagador_hmac: 1}` | parcial `{"huella_pagador_hmac": {"$exists": true}}` | No único: antifraude y garantía de 7 días de PayPal |
| `{estado_proveedor: 1, sincronizado_en: 1}` | - | Reconciliación completa |
| `{proximo_aviso.estado: 1, proximo_aviso.programado_para: 1}` | parcial `{"proximo_aviso.estado": "programado"}` |  |

## `promos_social` y `periodos_social`

| Colección | Clave | Uso |
|---|---|---|
| `promos_social` | `{cuenta_id: 1}` | Cartera del titular. |
| `promos_social` | `{estado: 1, solicitado_en: 1}` | Cola privada de revisión, ordenada por fecha de solicitud. |
| `promos_social` | `{correo_pendiente_en: 1}` | Avisos de cupones listos para enviar o reintentar. |
| `periodos_social` | `_id = cuenta_id` | Período de días canjeados, actualizado junto con los cupones en una transacción. |

Dos reservas en `uniq` impiden repetir una red por cuenta o aprobar el mismo nombre de usuario normalizado en la misma red. Esta segunda reserva usa un HMAC para evitar exponer el nombre en el índice.

## `facturas`

| Clave | Opciones | Nota |
|---|---|---|
| `{proveedor: 1, factura_ref: 1}` | **único** |  |
| `{cuenta_id: 1, periodo_fin: -1}` | - |  |
| `{suscripcion_id: 1, estado: 1}` | - |  |
| `{charge_ref: 1}` | parcial `{"charge_ref": {"$exists": true}}` |  |

## `reembolsos`

| Clave | Opciones | Nota |
|---|---|---|
| `{idem: 1}` | **único** |  |
| `{proveedor: 1, refund_ref: 1}` | **único** parcial `{"refund_ref": {"$exists": true}}` | Un reembolso externo único por proveedor |
| `{huella_tarjeta_hmac: 1}` | **único** parcial `{"ruta": "garantia_7d", "estado": {"$in": ["solicitado", "aprobado", "pendiente_proveedor", "exitoso"]}}` | Una garantía de 7 días por método de pago; no aplica a rutas legal/menor |
| `{huella_pagador_hmac: 1}` | **único** parcial `{"ruta": "garantia_7d", "estado": {"$in": ["solicitado", "aprobado", "pendiente_proveedor", "exitoso"]}}` | Una garantía de 7 días por pagador de PayPal |
| `{cuenta_id: 1, creado_en: -1}` | - |  |
| `{estado: 1, sincronizado_en: 1}` | parcial `{"estado": {"$in": ["aprobado", "pendiente_proveedor", "fallido"]}}` | Reconciliación de reembolsos no terminales |
| `{retener_hasta: 1}` | - | Barrido fiscal; no TTL |

## `disputas`

| Clave | Opciones | Nota |
|---|---|---|
| `{proveedor: 1, dispute_ref: 1}` | **único** |  |
| `{cuenta_id: 1, estado: 1}` | - |  |
| `{charge_ref: 1}` | - |  |
| `{estado: 1, sincronizado_en: 1}` | parcial `{"estado": {"$in": ["abierta", "evidencia_enviada", "advertencia"]}}` | Reconciliación de disputas abiertas |

## `eventos_webhook`

| Clave | Opciones | Nota |
|---|---|---|
| `{proveedor: 1, evento_id: 1}` | **único** |  |
| `{estado: 1, siguiente_intento_en: 1}` | parcial `{"estado": {"$in": ["pendiente", "en_proceso"]}}` | Cola del trabajador; en_proceso con lease vencido se reclama |
| `{clave_economica: 1, recibido_en: 1}` | - |  |
| `{estado: 1, recibido_en: 1}` | parcial `{"estado": "fallido"}` | Alerta y revisión |
| `{purgar_en: 1}` | TTL (0 s) | TTL de purga. aplicado_en/descartado + 400 d. Nunca se escribe en pendiente/en_proceso/fallido. |

## `derechos`

| Clave | Opciones | Nota |
|---|---|---|
| `{cuenta_id: 1}` | **único** |  |

## `intentos_pago`

| Clave | Opciones | Nota |
|---|---|---|
| `{intento_id: 1}` | **único** |  |
| `{cuenta_id: 1}` | **único** parcial `{"estado": {"$in": ["creado", "en_navegador", "pagado_pendiente_webhook"]}}` | Reserva de un solo intento pagable por cuenta antes de iniciar el pago |
| `{checkout_session_id: 1}` | **único** parcial `{"checkout_session_id": {"$exists": true}}` |  |
| `{proveedor: 1, proveedor_ref: 1}` | **único** parcial `{"proveedor_ref": {"$exists": true}}` | Una suscripción de PayPal pertenece a un solo intento |
| `{purgar_en: 1}` | TTL (0 s) | TTL de purga. cerrado_en + 24 h. |

## `codigos_referido`

| Clave | Opciones | Nota |
|---|---|---|
| `{codigo: 1}` | **único** |  |
| `{dueno_tipo: 1, dueno_id: 1}` | **único** parcial `{"activo": true}` | Un código activo por dueño |

## `canjes`

| Clave | Opciones | Nota |
|---|---|---|
| `{invitado_tipo: 1, invitado_id: 1, tipo: 1}` | **único** |  |
| `{invitado_cuenta_id: 1, tipo: 1}` | **único** parcial `{"invitado_cuenta_id": {"$exists": true}, "estado": {"$in": ["registrado", "elegible", "contado", "en_revision"]}}` | Heredado a la cuenta: no se puede volver a canjear el mismo tipo |
| `{idem: 1}` | **único** |  |
| `{dueno_id: 1, estado: 1, ciclo: 1}` | - |  |
| `{hash_senal: 1, dueno_id: 1}` | parcial `{"hash_senal": {"$exists": true}}` |  |
| `{creado_en: 1}` | - |  |

## `cupones`

| Clave | Opciones | Nota |
|---|---|---|
| `{dueno_id: 1, ciclo: 1}` | **único** |  |
| `{dueno_id: 1}` | **único** parcial `{"estado": "pendiente"}` | Un cupón pendiente por dueño; evita 30+40 apilados |
| `{purgar_en: 1}` | TTL (0 s) | TTL de purga. cierre + 90 d. |

## `recompensas`

| Clave | Opciones | Nota |
|---|---|---|
| `{sujeto_tipo: 1, sujeto_id: 1, estado: 1}` | - |  |
| `{origen_canje_id: 1, tipo: 1, sujeto_tipo: 1}` | **único** | Un premio por canje, tipo y sujeto |
| `{migrada_de_id: 1}` | **único** parcial `{"migrada_de_id": {"$exists": true}}` | Cada recompensa migra una sola vez |
| `{purgar_en: 1}` | TTL (0 s) | TTL de purga. cierre + 90 d. |

## `creditos`

| Clave | Opciones | Nota |
|---|---|---|
| `{cuenta_id: 1, ventana_inicio: 1}` | **único** |  |
| `{purgar_en: 1}` | TTL (0 s) | TTL de purga. ventana_fin + 40 d. |

## `aceptaciones`

| Clave | Opciones | Nota |
|---|---|---|
| `{sujeto_tipo: 1, sujeto_id: 1, seq: 1}` | **único** |  |
| `{sujeto_tipo: 1, sujeto_id: 1, documento_codigo: 1, creado_en: -1}` | - |  |
| `{ctx.intento_id: 1}` | parcial `{"ctx.intento_id": {"$exists": true}}` | Liga la aceptación con el intento de Checkout (H-14) |
| `{ctx.clave_publica_hash: 1}` | **único** parcial `{"accion": "instalacion_eliminada"}` | Lápida de instalación eliminada: permite pedir la constancia después (H-08) |

## `lista_registro`

| Clave | Opciones | Nota |
|---|---|---|
| `{correo: 1}` | **único** |  |
| `{cupo_n: 1}` | **único** parcial `{"cupo_n": {"$exists": true}}` | Máximo 50 confirmados |
| `{estado: 1}` | - |  |
| `{purgar_en: 1}` | TTL (0 s) | TTL de purga. Pendiente: creado_en + 48 h (se borra purgar_en al confirmar). Confirmado/baja: +30 d tras apertura o baja. |

## `lista_antifraude`

| Clave | Opciones | Nota |
|---|---|---|
| `{hmac_correo: 1}` | **único** parcial `{"hmac_correo": {"$exists": true}}` |  |
| `{hmac_install_id: 1}` | **único** parcial `{"hmac_install_id": {"$exists": true}}` |  |
| `{hmac_huella_pago: 1}` | **único** parcial `{"hmac_huella_pago": {"$exists": true}}` |  |
| `{purgar_en: 1}` | TTL (0 s) | TTL de purga. 24 meses. |

## `bajas`

| Clave | Opciones | Nota |
|---|---|---|
| `{sujeto_tipo: 1, sujeto_id: 1, estado: 1}` | - |  |
| `{purgar_en: 1}` | TTL (0 s) | TTL de purga. 24 meses tras la baja o al prosperar la apelación. |

## `senales_tmp`

| Clave | Opciones | Nota |
|---|---|---|
| `{clave: 1}` | **único** |  |
| `{purgar_en: 1}` | TTL (0 s) | TTL de purga. 24 h (login, altas) o 7 d (referidos, sal semanal). |

## `integridad_obs`

| Clave | Opciones | Nota |
|---|---|---|
| `{sujeto_tipo: 1, sujeto_id: 1, observada_en: -1}` | - |  |
| `{purgar_en: 1}` | TTL (0 s) | TTL de purga. observada_en + 90 d. |
