# CLOUD-C1 - Pendientes tras la reconciliación con `ferimenty-licensing`

Origen: integración de `slice/c1-formatos` (código) y `slice/c1-contrato` (documentos), 2026-11-20. El código y los vectores mandan en bytes y nombres. Aquí queda lo que **no** se resolvió en la integración. Ninguno bloquea congelar el contrato provisional; todos bloquean la implementación indicada.

## Resuelto en la integración (resumen)

| Discrepancia | Resolución |
|---|---|
| Claims de FRL1/FTK1 con nombres distintos (`cnf_firma`, `gracia_s`, `llave_lease_hash`, `FTK1.exp`, `tipo/alcance`, `derechos_version`) | Documentos corregidos; tabla de correspondencia en CLOUD-C1 §4.4; `tipo`/`alcance`/`derechos_version` quedan como proyección o columna de servidor, no claims |
| `dispositivo_id` de 32 hex frente a `did` de 64 hex | Esquemas, OpenAPI y ejemplos a 64 hex |
| `fuente.tipo` (`cuota_dia`, `bono`, `creditos`, `premium_sin_cuota`) | Ahora `dia`, `extra`, `regen`, `credito`, `libre` (como `reserva.fuente` de FTK1) |
| Patrón de tokens `^[A-Za-z0-9_-]+$` (sin los puntos del sobre) | Patrón `MAGIC.kid.carga.firma` para `frl1`, `ftk1`, `fta1`, `frv1`, `fks1` |
| Falta el recibo FTA1 en la activación | `ActivarRespuesta.fta1` (requerido); `cierre_hasta` = `FTA1.cerrar_hasta` |
| `ListaRevocacion` con `entradas[]`/`firma` y acciones `levantar` | Sustituida por el token `frv1` (estado vigente completo); en Mongo `firma` pasa a `frv1` |
| Sin endpoint para el conjunto de claves FKS1 | Nueva operación `GET /v1/claves` (58 operaciones) |
| Falta `nonce` en la petición de ticket | `TicketSolicitud.nonce` requerido; `tickets.nonce`/`idx_ledger` opcionales |
| Prueba de posesión descrita con «≤ 2 min» y cabeceras sueltas | Descrita como token FPP1 en `Ferimenty-Signature`: `dest`, ventana ≤ 240 s, tolerancia 120 s |
| Estado `RevocationListStale` y códigos de error sin correspondencia | CLOUD-C1 §4.5; nuevo código `version_obsoleta` (426) |
| Pase/referido sin tope de 48 h en el código | Añadido `PROMO_LEASE_SECS` en `license.rs` con pruebas (`tests/promo_lease.rs`) |
| Máscara RE-17 sin código | Nuevo `integrity.rs` (posiciones fijas, versión, rechazo de bits desconocidos) |
| P-2 · Vectores de máscara RE-17 v1 | `integrity.json` se genera con `vectors_are_up_to_date` y lo consumen las pruebas Rust y Node |

## Pendientes (para un slice posterior)

| # | Pendiente | Quién / cuándo | Criterio de salida |
|---|---|---|---|
| P-1 | **Integrar `possession::http_destination`** en el cliente y los adaptadores HTTP. El constructor y los vectores Rust/Node ya fijan nombre configurado en minúsculas y ruta/query literal. | C6/C5, antes del E2E | Cliente y servidor construyen el mismo destino con la petición real. Validar autoridad en el adaptador y probar la ruta original a través del proxy. [Formatos §2.6](LICENCIAS-FORMATOS.md#26-prueba-de-posesión-fpp1-h-05) |
| P-3 | **Cuentas de riesgo y lease de 7 días**: el crate valida `adaptable`, pero la decisión de cuándo emitirlo es de la función `f` y de las señales de baja (C6) | C6 | Pruebas CT-LS-* con baja nivel 1, disputa y banderas repetidas |
| P-4 | **Regeneración web como un video del mismo esfuerzo** (marcada [D] en LICENCIAS-FORMATOS §6) frente a la ventana de 72 h (PD-7) | Dueño y C6 | Decisión escrita; caso en `quota.json` |
| P-5 | **Cierre y reposición de `credito`** con la unidad en medios créditos: el ledger Mongo usa `cantidad_original` en semicréditos, el motor de cuotas usa `WebPeriod`; falta el mapa de periodo de crédito (`periodo` de FTK1 es el día UTC de emisión) | C6 | Prueba CT-CR-* que reponga al periodo de créditos original |
| P-6 | **Alcance offline de pase y referido** (F-8, PD-6): el contrato lo fija solo en línea; cambiarlo implica `generacion_offline` por fuente y quitar el tope de 48 h | Dueño | Decisión PD-6 |
| P-7 | **Verificación de `Ferimenty-Timestamp`**: pasó a informativo; decidir si se elimina de las operaciones | X1 | OpenAPI sin el parámetro o con regla explícita |
| P-8 | **Custodia y rotación de la raíz** (`llaves_servicio`, ceremonia Q12) y servicio que emite el FKS1 | X3/C1b | Ceremonia documentada; FKS1 de producción firmado fuera de línea |
| P-9 | **Cifrado de bundles** (AES-GCM, sellado X25519): el crate solo firma las huellas | C4b | Vectores de sellado y apertura |
| P-10 | **Verificaciones de PayPal (DD-16)**: Subscriptions y Billing Plans para una cuenta Business mexicana, monedas USD y MXN, tarifa y aprobación de micropagos, comisión devuelta en reembolsos, `start_time` futuro para la sucesora, mapeo de etapas de disputa, retención de fondos y comisión de disputa | Dueño (cuenta) y X2b (sandbox), antes de abrir el cobro con PayPal | Cada punto con fuente y fecha o resultado de sandbox; `x-habilitado: true` del webhook |
| P-11 | **Trabajador completo de webhooks (H-01 §2, 5, 6, 8, 9)**: outbox de efectos externos, reclamo con `worker_id`, reconciliación nocturna y a demanda, `POST /v1/admin/eventos/{id}/reencolar` y `/v1/admin/reconciliacion`. Hoy `process_pending` hace un barrido mínimo y `apply_event` converge relevendo al proveedor | X2 | CT-WH-5 y CT-WH-7 en verde con Stripe en modo test |
| P-12 | **Reembolsos, disputas y garantía de 7 días** en el adaptador Stripe y en `f` (`terminated_at`, `dispute_open` quedan fijos en `apply_event`) | X2 / dueño (DD-11) | CT-RF-* y CT-DP-* |
| P-13 | **Servidor Cloud de producción**: `ferimenty-cloud` es solo desarrollo (llaves derivadas de un secreto local, correo a archivo, CAPTCHA permisivo, solo loopback) | X3 / C1b | FKS1 firmado fuera de línea (P-8), correo y CAPTCHA reales |
| P-14 | **Facturas e ítems de Stripe**: `fetch_subscription` lee solo las 100 facturas más recientes (ignora `has_more`) y usa el primer ítem de la suscripción; paginar o rechazar suscripciones con más de un ítem | X2 | Prueba con más de 100 facturas y con una suscripción de dos ítems |
| P-15 | **Archivo de correo de desarrollo** (`FileMailer`): crearlo con modo `0600` porque contiene códigos de acceso (solo desarrollo; desaparece con el correo real) | X3 / C1b | Permisos verificados o `FileMailer` sustituido |
