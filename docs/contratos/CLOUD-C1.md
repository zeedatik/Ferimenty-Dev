# CLOUD-C1 - Contrato de la nube de Ferimenty

`CLOUD_CONTRACT_VERSION = 1` · Slice C1a · 2026-11-20 · **Borrador de contrato para revisión (X5) y congelación por el dueño**

Marcas: **[VERIFICADO fuente, fecha]** lectura de página oficial ese día; **[ESTIMACIÓN]** cálculo o supuesto propio; **[D]** decisión de este contrato; **[PD-n]** *propuesta pendiente del dueño* (§8); **[PREVIO]** conocimiento previo sin reverificar. Los documentos 18-22 no se editan aquí: lo que este contrato exige cambiar en ellos está en [`CLOUD-C1-CAMBIOS-REQUERIDOS.md`](CLOUD-C1-CAMBIOS-REQUERIDOS.md).

## 0. Qué es y qué lo acompaña

| Entregable | Archivo |
|---|---|
| Este contrato (actores, confianza, reglas, resolución de H-01..H-19) | `docs/contratos/CLOUD-C1.md` |
| API (OpenAPI 3.1, 61 operaciones; validada con `@redocly/cli lint`) | [`cloud-api.openapi.yaml`](cloud-api.openapi.yaml) |
| 29 `$jsonSchema`, índices, TTL y ejemplos válidos/inválidos | [`cloud-mongo-schemas/`](cloud-mongo-schemas/) (`python3 -I check_schemas.py`) |
| Máquinas de estado con Mermaid y tablas | [`cloud-state-machines.md`](cloud-state-machines.md) |
| Formatos y criptografía de licencias (crate `ferimenty-licensing`, vectores) | [`LICENCIAS-FORMATOS.md`](LICENCIAS-FORMATOS.md) |
| Reconciliación con el código y trabajo diferido | [`CLOUD-C1-PENDIENTES.md`](CLOUD-C1-PENDIENTES.md) |
| Casos Given/When/Then y trazabilidad hallazgo → prueba | [`CLOUD-PRUEBAS-ACEPTACION.md`](CLOUD-PRUEBAS-ACEPTACION.md) |
| Cambios que exige en docs 05/18/19/21/22 | [`CLOUD-C1-CAMBIOS-REQUERIDOS.md`](CLOUD-C1-CAMBIOS-REQUERIDOS.md) |

**Frontera con C1b.** Los bytes de `FRL1` (licencia), `FTK1` (ticket), la firma de peticiones y sus vectores los define el crate `crates/ferimenty-licensing` (C1b). Este contrato **no los redefine**: fija qué *claims y campos* deben existir, sus reglas de vigencia y qué cubre cada prueba de posesión. Si el código de C1b difiere en un nombre o en el orden de un bit, **prevalece el código** y se corrige este texto (reconciliación hecha en la integración de C1a+C1b: ver §4.4 y [`CLOUD-C1-PENDIENTES.md`](CLOUD-C1-PENDIENTES.md)). La API los transporta como cadenas opacas con la forma `MAGIC.kid.carga.firma` (`frl1`, `ftk1`, `fta1`, `frv1`, `fks1`; las respuestas incluyen ejemplos generados de `crates/ferimenty-licensing/tests/vectors/`). Formatos: [`LICENCIAS-FORMATOS.md`](LICENCIAS-FORMATOS.md).

**No alcance.** No hay código Rust de producción. Quedan fuera de C1a: `llaves_servicio` y `bundles_activos` (custodia y rotación: C1b/X3), `credenciales`/`sesiones`/`tokens_verificacion` (ya en 05), H-10 (portabilidad, X6) y H-20/H-21 (índice y línea base: se tratan en CAMBIOS).

## 1. Actores

| Actor | Rol | Confianza |
|---|---|---|
| App local Ferimenty | Genera con el hardware del usuario; guarda `install_id`, claves del dispositivo, token de actualización y licencia en el almacén del SO | **No confiable**: todo lo que pueda editarse es sugerencia |
| Servidor MCP local y LLM | Llama herramientas; nunca posee claves ni licencia | **Hostil** (contenido y órdenes son datos) |
| Navegador del sistema | Único lugar de contraseña, A2F y pago | Confiable solo en el dominio oficial |
| Sitio oficial `ferimenty.<dominio>` (W1/W3) | Registro, login, consentimiento de vinculación, Checkout/Portal, referidos | Confiable (CSP estricta) |
| Cloud API (X1 auth, X8 enlace, X2 pagos, C6 licencias/tickets) | Autoridad de cuentas, derechos, ledger y revocación | Autoridad |
| Trabajador de webhooks / reconciliador | Aplica eventos y converge con el proveedor | Autoridad (interno) |
| Stripe y PayPal (DD-16: dos proveedores tras el puerto `PaymentProvider`) | Cobro, reembolsos, disputas; fuente del hecho económico | Confiable solo tras verificar la firma del webhook **y** releer el objeto a su API |
| Mongo (replica set de un miembro) | Estado durable y transacciones | Autoridad de datos |
| Resend (+ respaldo) | Correo de acceso, avisos, confirmaciones | Mensajero, no autoridad |
| Administración (ADM) | Decisiones humanas (reembolso discrecional, baja) | Confiable con factor independiente (ADM-05) |

```mermaid
flowchart LR
  subgraph NC["No confiable"]
    APP["App local"]
    MCP["MCP + LLM"]
  end
  NAV["Navegador (dominio oficial)"]
  subgraph CL["Cloud (frontera de confianza)"]
    SIT["Sitio / API web"]
    ENL["X8 enlace"]
    LIC["C6 licencias y tickets"]
    PAG["X2 pagos"]
    WRK["Trabajador + reconciliador"]
    DB[("Mongo RS")]
  end
  ST["Stripe"]
  MCP --> APP
  APP -- "firma de dispositivo, TLS" --> ENL
  APP -- "firma de dispositivo, TLS" --> LIC
  APP -. "abre solo host fijo" .-> NAV
  NAV --> SIT --> ENL
  NAV -- "Checkout alojado" --> ST
  ST -- "webhook firmado" --> PAG --> DB
  WRK <-- "relee objeto / lista" --> ST
  WRK --> DB
  ENL --> DB
  LIC --> DB
```

**Límites de confianza (reglas duras).**
1. Nada del cliente entra a una decisión de negocio sin verificación en servidor: cuotas, tickets, canjes, cupones, vigencia y revocación viven en Mongo.
2. El payload de un webhook es una *pista*: el efecto se calcula releyendo el objeto al proveedor (Stripe no garantiza el orden de entrega y puede enviar eventos duplicados [VERIFICADO docs.stripe.com/webhooks, 2026-11-20]).
3. `success_url` de Checkout y la página de éxito no confirman nada; solo el webhook o la reconciliación.
4. La app solo abre `https://` + host exacto compilado + ruta fija (LIC-21). El servidor jamás devuelve una URL que la app abra.
5. El texto hacia el LLM es fijo y breve; sin rutas, llaves ni datos de licencia (MCP-12, MCP-18).

## 2. Decisiones aplicadas y propuestas

| Decisión | Tratamiento en C1 |
|---|---|
| DD-1 | Alta anónima por instalación (`POST /v1/instalaciones`); sujeto tipado `instalacion\|cuenta` en toda colección de uso |
| DD-2 | Lease premium de hasta 35 días, una sola gracia de 3 días, alcance offline explícito (H-05) |
| DD-3 / H-19 | Día UTC para cuotas, pases, topes de referidos y ventanas; `zona` solo presentación |
| DD-4 | Un canje por tipo (P/F) por sujeto, heredado a la cuenta (H-07) |
| DD-5 | IP solo como HMAC con sal rotativa (24 h; 7 d referidos) en `senales_tmp`; retención corta |
| DD-10 | Máscara RE-17 v1 con retención de 90 días ejecutable (H-06) |
| DD-11 | Rutas de reembolso de la propuesta aprobada, sujetas a abogado (H-15) |
| DD-12 | Premium sin tope en local/MCP: el ticket de premium emite ledger pero no descuenta; los créditos solo existen en web: bajo 1, medio 1.5, alto 2; tope premium web 40 créditos/ventana mensual (H-18) |
| DD-13 | Cuenta, login y cobro solo en la web; app = PKCE + loopback (`127.0.0.1`), respaldo de código de dispositivo; consulta hasta ver el pago confirmado por webhook |
| **DD-14** (2026-11-20) | **No habrá firma de código de la app.** El cobro no depende de ella. La integridad se apoya en el servidor (lista blanca de `build_id` y `min_version`), SHA-256 publicado y firma minisign propia del manifiesto. Sustituye lo que DD-9 pedía antes del cobro (H-12) |
| **CA-1 = A** [PD-1] | Un ticket `video` por proyecto, emitido en el primer paso que carga activos P1 |
| **CA-3 = B** [PD-2] | X1 auth, X8 enlace, X2 pagos, **C6** licencias/tickets/referidos/revocación en el mismo servicio (propietario por operación: `x-owner` en el OpenAPI) |
| **CA-4** [PD-3] | 15 min para activar desde la emisión; 12 h desde la primera activación para cerrar |
| **Q24** [PD-4] | Se conserva `huella_tarjeta_hmac` (HMAC de `card.fingerprint`), vida de la cuenta, declarada en privacidad |

Las filas marcadas son *propuestas*: el contrato queda congelable con ellas, pero el dueño puede cambiarlas (§8 lista el impacto de cada cambio).

## 3. Convenciones transversales

### 3.1 Sujeto, nombres y tiempo
- `sujeto_tipo ∈ {instalacion, cuenta}` + `sujeto_id`; en cuentas de pago `cuenta_id` (ObjectId). Se retiran `usuario_id`/`usuario` de las colecciones nuevas (H-04: los nombres divergentes eran fuente de índices mal formados); `aceptaciones` pasa de `usuario` a `cuenta`.
- Todo instante es UTC con **reloj del servidor**. `dia_utc` = `AAAA-MM-DD`. Ningún cálculo de negocio usa zona horaria.

### 3.2 Idempotencia y operación
- Toda petición mutante de la app lleva `Ferimenty-Operation` (UUID). El servidor guarda el resultado asociado a (sujeto, operación) y un reintento devuelve **ese mismo resultado**, sin otra transición ni descuento. Misma operación con cuerpo distinto → 409 `operacion_distinta`.
- Idempotencia con proveedores: clave determinista `<objeto>:<id>:<efecto>` como `Idempotency-Key` de Stripe. Stripe conserva las claves al menos 24 h y rechaza una clave reutilizada con otros parámetros [VERIFICADO docs.stripe.com/api/idempotent_requests, 2026-11-20]; por eso una reconciliación posterior a 24 h se apoya además en la clave natural (`refund_ref`, `dispute_ref`) y no solo en la clave de idempotencia.

### 3.3 Prueba de posesión (lo que debe cubrir la firma; H-05)
Cada petición lleva en `Ferimenty-Signature` un token **FPP1** (crate C1b, `possession.rs`) firmado con la clave Ed25519 del dispositivo. Su carga canónica liga **`method`, `dest` (host en minúsculas + ruta + query, sin esquema), `body_sha256` (cuerpo en bruto), `op_id` (= `Ferimenty-Operation`), `did`, `kid` (`dev-` + 16 primeros hex del `did`), `iat` y `exp`**; ventana `exp − iat ≤ 240 s` y tolerancia de 120 s hacia el futuro en `iat` (sustituye el «≤ 2 min» provisional; `Ferimenty-Timestamp` pasa a ser informativo). El servidor reconstruye método, destino, cuerpo y operación de la petición real y los compara con la prueba. Un mensaje firmado para otro método, destino, cuerpo u operación no valida (vectores `tickets.json › possession`; casos `CT-LS-8`). El dispositivo tiene **dos claves**: Ed25519 (firma/posesión) y X25519 (sellado de llaves); `instalaciones` y `licencias` guardan sus hashes. Las respuestas de la app van firmadas por el servicio (`Ferimenty-Response-Signature`) e incluyen `hora_servidor`.

### 3.4 Errores uniformes
`application/problem+json` con `type` (`https://ferimenty.<dominio>/errores/<code>`), `title`, `status`, `code` estable, `detail` fijo y `request_id`. Códigos: `validacion`, `no_autenticado`, `firma_invalida`, `posesion_invalida`, `replay`, `operacion_distinta`, `clave_discordante`, `instalacion_eliminada`, `limite_altas`, `limite_tasa`, `aceptaciones_faltantes`, `cuota_diaria_agotada`, `esfuerzo_no_permitido`, `creditos_agotados`, `ticket_ya_activado`, `ticket_expirado`, `ticket_estado_invalido`, `licencia_revocada`, `dispositivos_maximos`, `intento_en_curso`, `suscripcion_activa`, `disputa_abierta`, `cupo_lleno`, `codigo_invalido`, `fase_w_no_habilitada`, `mantenimiento`, `version_obsoleta` (HTTP 426: `min_version` de la licencia o de FRV1, o `build_id` bloqueado; equivale al estado `VersionTooOld` del cliente), `429` + `Retry-After` solo por límites de red (H-09).

### 3.5 Límites de tasa
Cada operación del OpenAPI lleva `x-rate-limit` con los valores de 18 §10.2 (iniciales, calibrables). `red` = por HMAC de IP (puede dar 429). `sujeto` = por cuenta/instalación/dispositivo. Los límites que protejan la existencia de cuentas **no** cambian la respuesta (§6, H-09). Los contadores viven en `senales_tmp` (sobreviven a un reinicio).

## 4. Derechos: `derechos = f(estado)` (H-02)

### 4.1 Entrada y salida
```
f(ahora, suscripcion, facturas[], reembolsos[], disputas[], recompensas[], bajas[], cuenta) -> Derechos
Derechos = { version, plan_efectivo, esfuerzo_max, premium_hasta_nominal, lease_hasta_max,
             fuentes[], bloqueos[], videos_extra }
fuente   = { tipo: suscripcion_pagada|dias_referido|pase_dia|ajuste_admin, ref, desde, hasta,
             gracia_s, alcance: [online, offline], estado: activa|suspendida|revocada|vencida }
```
`f` es **pura**: no lee reloj ni red (el `ahora` entra por parámetro), no escribe, y no depende del orden de los eventos que produjeron su entrada. El trabajador la ejecuta dentro de la transacción de aplicación y guarda el resultado en `derechos` con `version + 1` y `entrada_hash` (hash de la entrada, para auditoría y para detectar entradas repetidas). Nunca se edita `derechos` a mano; un ajuste humano es una fuente `ajuste_admin` con motivo y autor.

### 4.2 Reglas y precedencia (de mayor a menor)
| # | Regla | Efecto |
|---|---|---|
| P1 | Cuenta cerrada, menor (procedimiento de 09/13) o baja nivel 3 | `bloqueos` y **todas** las fuentes de la cuenta `revocada`/`suspendida` (conducta o protección del sujeto). Baja nivel 2: `suspendida` hasta `suspension_hasta` |
| P2 | Disputa **abierta** sobre un cargo | La fuente `suscripcion_pagada` de **esa factura** pasa a `suspendida`; no se acepta reembolso del mismo cargo (409 `disputa_abierta`); no se renueva el lease; las demás fuentes siguen |
| P3 | Reembolso con `extingue_derecho = true` en estado `aprobado`, `pendiente_proveedor` o `exitoso` | La fuente de **ese periodo** termina en `derecho_termina_en` (momento de la aprobación). Un reembolso `fallido` **no** devuelve el acceso (ver 4.3) |
| P4 | Reembolso parcial con `extingue_derecho = false` | Se registra como compensación; el derecho no cambia |
| P5 | Factura no `pagada` (`abierta`, `borrador`, `anulada`, `incobrable`) | No existe fuente: `active` con factura sin pagar **no** da premium |
| P6 | Suscripción `past_due` | La fuente es la del último periodo **pagado**; vale hasta `hasta + gracia_s` (3 d) **una sola vez**. `unpaid`/`canceled`/`incomplete_expired`: hasta el fin del periodo ya pagado (o `derecho_termina_en` si hubo reembolso) |
| P7 | `cancel_at_period_end` | Sin cambio hasta `periodo_fin`; nunca extiende |
| P8 | Fuentes promocionales (`dias_referido`, `pase_dia`) | Independientes: la unión `premium_hasta_nominal = max(fuentes activas)`; un reembolso de la suscripción **no** las borra, salvo P1 |

**Pagos y reembolsos de un periodo histórico.** Cada hecho económico se imputa a la fuente de *su* factura. Si ese periodo ya terminó (`hasta < ahora`), un reembolso o una disputa perdida **no revocan retroactivamente** nada ni quitan derechos del periodo vigente: se anotan (`compensacion_historica`, y una señal `pago` para `bajas`). Una factura pagada que llega tarde crea su fuente `[periodo_inicio, periodo_fin]`; si ya venció, no concede nada.

### 4.3 Cómo se restablece el acceso
- **Disputa ganada o retirada:** la entrada deja de contener la disputa abierta ⇒ `f` vuelve a producir la fuente (sin bandera que olvidar). Se escribe una entrada `revocaciones.accion = levantar` por cada revocación que causó la disputa; se emiten licencias **nuevas** (los `jti` revocados no resucitan).
- **Disputa perdida:** equivale a reembolso extintivo (P3) y suma señal `pago`.
- **Reembolso fallido o cancelado:** el acceso ya terminó con la aprobación; no se restablece solo. Se genera alerta y tarea humana: reintentar el reembolso, o `ajuste_admin` con auditoría (ADM-09) que restablece.
- **Apelación de baja que prospera:** se borra la baja (24 meses) y se restablece por la misma vía.

### 4.4 Lease y vigencia (H-05)
- `fuente_hasta` = mayor `hasta` entre fuentes con `alcance ∋ offline` (solo `suscripcion_pagada`); en FRL1 viaja como `lease.fuente_hasta` (fin del periodo **sin** gracia).
- **`exp = min(lease.fuente_hasta + gracia_dias·86400, iat + 35 d)`** con `gracia_dias = 3` aplicada una sola vez (la mora no suma otros 3 días). Cuentas con baja nivel 1, disputa o banderas repetidas: `lease.adaptable = true` y `exp ≤ iat + 7 d` [PD-5]. Nunca `exp > periodo_fin + 3 d`. El crate rechaza al firmar y al verificar cualquier `exp` que exceda esa fórmula, y gratis usa `exp ≤ iat + 48 h`.
- Fuentes promocionales (`pase`, `referido`): `lease.fuente` distinta de `suscripcion`, `gracia_dias = 0`, `generacion_offline = false` y **`exp ≤ iat + 48 h`** (regla añadida al crate en la integración, con pruebas) [PD-6 respondiendo la pregunta nueva 1 de doc 20].
- Banner: 4 días antes del **menor** entre `premium_hasta` y `exp`.
- Un `403 licencia_revocada` firmado obliga al cliente a **borrar la autorización local** aunque `exp` siga vigente; el cliente también rechaza cualquier licencia con `rev_epoch` menor al mayor visto (H-05) y queda en `RevocationListStale` si su lista local es más vieja que el `rev_epoch` que exige la licencia (no falla abierto).
- **Claims de `FRL1` (fuente de verdad: `LICENCIAS-FORMATOS.md §2.1` y `license.rs`)**: `ver, iss, kid, sub, sub_tipo, jti, cnf, plan, esfuerzo_max, premium_hasta, tope_dia, regen_por_video, zona, iat, exp, bundle_min, rev_epoch, min_version, lease` (+ `crit` opcional); `lease = {fuente, fuente_hasta, gracia_dias, generacion_offline, adaptable, bundle_max, llave_sellada_sha256, cnf_cifrado}` o `null` en gratis. `FTK1`: `ver, iss, kid, tid, sub, sub_tipo, did, tipo, esfuerzo, modo, proyecto_ref, parent_tid, nonce, idx_ledger, emitido, activar_hasta, min_version, rev_epoch, reserva{fuente, periodo, cantidad, grant_id}`. El plazo de cierre **no** va en `FTK1` sino, firmado, en el recibo `FTA1.cerrar_hasta` (`ActivarRespuesta.fta1`). `FRV1`: `rev_epoch, iat, jtis, dids, kids, blocked_builds, min_version`. `FKS1`: `serial, iat, keys[{kid, pk, status, verify_until}]` firmado por la raíz.

**Correspondencia contrato anterior → código (la columna derecha manda).** Los campos de Mongo y de la API que no son claims se conservan como lectura del servidor.

| Nombre previo en este contrato | Nombre en el código / FRL1·FTK1 | Nota |
|---|---|---|
| `cnf_firma`, `dispositivo_id` | `cnf` (= `did`, SHA-256 hex **64** de la clave Ed25519) | `dispositivo_id` en Mongo/API pasa de 32 a 64 hex |
| `cnf_cifrado` | `lease.cnf_cifrado` | huella de la clave X25519 |
| `premium_hasta_nominal` | `premium_hasta` | en `derechos` (Mongo) se conserva `premium_hasta_nominal` como nombre interno de la función `f` |
| `fuente_hasta`, `bundle_max` | `lease.fuente_hasta`, `lease.bundle_max` | dentro de `lease` |
| `gracia_s` (segundos) | `lease.gracia_dias` (0..3) | `licencias.gracia_dias`; `derechos.fuentes[].gracia_s` sigue en segundos (interno de `f`) |
| `llave_lease_hash` | `lease.llave_sellada_sha256` | |
| `tipo (corto\|lease)`, `alcance[]` | **no son claims** | proyección del servidor: `tipo = lease` si `lease.fuente = suscripcion`; `alcance` = `p1_online` + `premium_ui` (premium) + `generar_offline` si `lease.generacion_offline` |
| `derechos_version` | **no viaja en FRL1** | solo columna de auditoría en `licencias` |
| `FTK1.exp`, `exp_activacion` | `FTK1.activar_hasta` | Mongo/API conservan `exp_activacion`; igual valor |
| `cierre_hasta` | `FTA1.cerrar_hasta` | Mongo/API conservan `cierre_hasta` |
| `fuente.tipo`: `cuota_dia`/`bono`/`creditos`/`premium_sin_cuota` | `reserva.fuente`: `dia`/`extra`/`credito`/`libre` y **`regen`** (nuevo) | `cantidad_original` en `credito` son semicréditos |
| `ListaRevocacion.entradas[]`+`firma` | `FRV1` (`jtis`, `dids`, `kids`, `blocked_builds`) en `frv1` | la lista firmada es el estado vigente; no hay `levantar` |
| `padre_ticket_id` | `FTK1.parent_tid` | y `nonce`/`idx_ledger` se guardan en `tickets` |
| `exp_activacion` ≤ 6 h | `MAX_ACTIVATE_WINDOW_SECS = 6 h`; valor operativo `ACTIVATE_WINDOW_SECS = 15 min` | CA-4 provisional |

### 4.5 Estados de evaluación y códigos
Estados del cliente (`LicenseState`, orden de evaluación: revocación → reloj → versión → lista obsoleta → tiempo): `Valid`, `ExpiringSoon{days_left}`, `InGrace`, `Expired`, `Revoked`, `ClockTampered`, `UnknownKey`, `BadSignature`, `VersionTooOld`, `RevocationListStale`. Correspondencia con la nube: `Revoked` ↔ `403 licencia_revocada` o entrada en FRV1; `VersionTooOld` ↔ `426 version_obsoleta`; `UnknownKey` ↔ el cliente descarga `GET /v1/claves` (FKS1) y reintenta; `RevocationListStale` ↔ el cliente descarga `GET /v1/revocaciones/lista` (FRV1); `ClockTampered` y `BadSignature` no tienen código de servidor (se detectan en el cliente; el servidor solo ve `posesion_invalida`/`firma_invalida` en peticiones). Errores de verificación del crate (`VerifyError`): `Malformed`, `UnsupportedVersion`, `UnknownCriticalField`, `NonCanonical`, `UnknownKey`, `KeyRevoked`, `KeyRetired`, `BadSignature`, `InvalidClaims`; hacia la API se proyectan en `firma_invalida` (peticiones) o en el estado anterior (licencias).

**Máscara de integridad v1** (RE-17/DD-10), posiciones verificadas contra `crates/ferimenty-licensing/src/integrity.rs`: bit0 `sig_invalid`, bit1 `pack_hash_mismatch`, bit2 `debugger_seen`, bit3 `dyld_env`, bit4 `clock_tamper`, bit5 `unsigned_build`; `mascara_v = 1`, valor máximo 63; otra versión o bits mayores se rechazan.

## 5. Mapa de datos y API
- Colecciones: 29, cada una con `$jsonSchema`, índices y ejemplos en [`cloud-mongo-schemas/`](cloud-mongo-schemas/) ([`indexes.md`](cloud-mongo-schemas/indexes.md)). Las de H-01..H-19 que importan: `eventos_webhook`, `facturas`, `reembolsos`, `disputas`, `derechos`, `tickets`, `ledger_uso`, `creditos`, `vinculos_app`, `canjes`, `aceptaciones`, `integridad_obs`.
- API: 61 operaciones en [`cloud-api.openapi.yaml`](cloud-api.openapi.yaml). Propietario por operación (`x-owner`): X1 (cuentas web, instalaciones, aceptaciones, lista W0), X8 (enlace), X2 (Checkout, Portal, reembolsos, webhooks), C6 (licencias, tickets, referidos, recibos), W1 (lista W0 de cara al sitio), X3 (salud).

## 6. Resolución de hallazgos

Formato: **Problema** → **Resolución** → **Dónde** (colección, endpoint, estado) → **Aceptación** (casos de [`CLOUD-PRUEBAS-ACEPTACION.md`](CLOUD-PRUEBAS-ACEPTACION.md)).

### H-01 · Webhooks como trabajo durable (crítico)
**Resolución.**
1. El endpoint verifica `Stripe-Signature` (cuerpo en bruto, tolerancia 300 s) y **persiste el evento como `pendiente` en `eventos_webhook`** (writeConcern majority + j) *antes* de devolver 2xx. Si Mongo falla: 503, para que Stripe reintente (hasta tres días en modo live [VERIFICADO docs.stripe.com/webhooks, 2026-11-20]).
2. Estados: `pendiente → en_proceso → aplicado | fallido`, más `descartado` (tipo irrelevante). `en_proceso` lleva `lease_hasta` (60 s) y `worker_id`: un trabajo cuyo lease venció **se reclama** con una actualización condicional (`estado ∈ {pendiente, en_proceso con lease vencido}`), así que una caída tras guardar el evento no lo pierde.
3. Una reentrega de un evento ya presente **no responde "aplicado" a ciegas**: si está `pendiente` o `en_proceso` vencido lo reencola; si está `aplicado`, 2xx sin efecto.
4. **Aplicar es convergente, no incremental**: el trabajador relee el objeto del proveedor (suscripción, factura, cargo, reembolso, disputa) y recalcula; el orden de llegada no importa. En **una transacción** de Mongo escribe `suscripciones`/`facturas`/`reembolsos`/`disputas`, ejecuta `f` y guarda `derechos(version+1)`, programa `efectos[]` (outbox) y marca el evento `aplicado`.
5. **Entrega ≠ efecto económico**: `clave_economica` (p. ej. `stripe:charge:ch_X:refunds`) identifica la ocurrencia; dos eventos que describen lo mismo se aplican una vez (el segundo termina `aplicado` con `resultado = sin_cambio` o `duplicado_economico`). Los efectos se persisten por clave natural (`refund_ref`, `dispute_ref`, `factura_ref`) con índices únicos.
6. **Efectos externos idempotentes**: cada `efecto` lleva `idem_ext = <objeto>:<id>:<efecto>` usado como `Idempotency-Key`; se ejecutan fuera de la transacción desde el outbox y se marcan `hecho`.
7. **Un solo Checkout pagable por cuenta**, aunque haya dos proveedores: índice único parcial `intentos_pago{cuenta_id}` en estados `creado|en_navegador|pagado_pendiente_webhook`, reservado en la misma transacción que crea la sesión (clave `intento:<id>`).
8. **Reintentos**: backoff 30 s, 2 min, 10 min, 30 min, 2 h, 6 h, 12 h, 24 h; tras 8 intentos → `fallido`, `alerta_emitida = true` y alerta a operaciones. Un `fallido` se reencola solo con `POST /v1/admin/eventos/{id}/reencolar` o por la reconciliación.
9. **Reconciliación completa** (nocturna y a demanda con `POST /v1/admin/reconciliacion`): recorre **todas** las suscripciones no terminales y las terminadas en los últimos 60 días, todos los reembolsos en `aprobado|pendiente_proveedor|fallido`, todas las disputas abiertas, las facturas `abierta` de 45 días y los intentos de pago sin cerrar; compara con el proveedor y, ante diferencia, **crea un evento `origen = reconciliacion`** que sigue el mismo camino. Estados terminales explícitos: reembolso `exitoso|fallido|cancelado|rechazado`; disputa `ganada|perdida|retirada`; suscripción `terminada`.
**Dónde.** `eventos_webhook`, `intentos_pago`, `facturas`, `reembolsos`, `disputas`, `derechos`; `POST /v1/webhooks/stripe`, `/v1/admin/*`; [máquina de webhook](cloud-state-machines.md#1-webhook-durable). **Aceptación.** CT-WH-1..CT-WH-10.

### H-02 · Contrato, factura, periodo, reembolso, disputa y suspensión (crítico)
**Resolución.** Cinco objetos separados (`suscripciones`, `facturas`, `reembolsos` por cargo con importe/moneda/estado y `extingue_derecho` fijado por la ruta, `disputas`, `bajas`/`bloqueos`) y la función pura de §4 con precedencia P1..P8, restablecimiento (§4.3) y tratamiento de periodos históricos. Un lease nunca se emite sin una fuente `pagada` (P5). **Dónde.** §4; `derechos.fuentes[]`, `reembolsos.extingue_derecho`, `revocaciones.accion = levantar`. **Aceptación.** CT-DR-1..CT-DR-11.

### H-03 · Vigencias y consumo del ticket (alto) [PD-1, PD-3]
**Resolución.**
- **CA-1 = A**: un ticket `video` por `proyecto_ref`, emitido al **primer paso que carga activos P1**. Los pasos que cargan P1 los declara el catálogo firmado (`bundles_activos.pasos_p1[]`); hoy: `run_stage` de etapas con P1, `run_all`, `assemble_video` y `regenerate_scene` (este usa un ticket `regen` hijo). Leer, editar guion, listar, `get_scene_preview`, `export_project` y `generate_voice` **no** consumen.
- **CA-4**: `emitido` vence a los **15 min** (`exp_activacion` en Mongo/API = `FTK1.activar_hasta`); `activado` vence a las **12 h** desde la **primera** activación (`cierre_hasta` en Mongo/API = `FTA1.cerrar_hasta`, firmado en el recibo `fta1` de la respuesta de activación).
- **Volver a usar el proyecto con ticket vigente** (emitido o activado, mismo proyecto y dispositivo): `POST /v1/tickets` devuelve el mismo ticket (`reutilizado = true`) sin nuevo descuento. Con ticket `completado`, otro paso P1 emite un ticket **nuevo y cuenta otra unidad** (en gratis); las exportaciones de resultados ya generados siguen disponibles sin ticket. Una regeneración (`regen`) hija se acepta mientras el padre esté `activado` o `completado` hace menos de 72 h [PD-7].
- **Misma operación = mismo resultado**: reintentar la activación con el mismo `Ferimenty-Operation` devuelve la respuesta guardada (`respuesta_activacion_sellada`, ya sellada al dispositivo) con `reintento_idempotente = true`, sin transición ni descuento. Otra operación sobre un ticket ya `activado` → 409 `ticket_ya_activado`. El mismo criterio rige para `completar`.
- **Carrera activar/expirar**: activar es `findOneAndUpdate({estado: emitido, exp_activacion > ahora})` y expirar es `{estado: emitido, exp_activacion ≤ ahora}`: son excluyentes; el reloj es el del servidor.
**Dónde.** `tickets`, `ledger_uso`; `POST /v1/tickets`, `/activar`, `/completar`; [máquina de ticket](cloud-state-machines.md#3-ticket). **Aceptación.** CT-TK-1..CT-TK-5.

### H-04 · Commit atómico de ledger, reserva y bonos (alto)
**Resolución.** `POST /v1/tickets` ejecuta **una transacción** (replica set obligatorio; sin transacciones el servicio responde 503 en `/readyz`):
1. Buscar `ledger_uso{sujeto, idem}`: si existe, devolver el ticket guardado (reintento tras commit).
2. Leer `derechos.version` y aplicar Q-01..Q-12.
3. Descontar de **una fuente**: `cuotas_dia` con actualización condicional `videos < tope` (gratis) → `recompensas.videos_extra` con `restante > 0 AND caduca_en > ahora` (Q-06, nunca con `high`) → `creditos` (solo web) → `premium_sin_cuota` (no descuenta).
4. Insertar `ledger_uso` `ticket_emitido` con `fuente = {tipo, ref, periodo, cantidad_original}` y `delta`.
5. Insertar `tickets` con `ledger_asiento_id`, `fuente`, `derecho_version`.
6. Máximo **un ticket `video` activo por dispositivo** (índice único parcial en `emitido|activado`).
Si cualquier paso falla, no queda reserva ni descuento. **Cierre único**: el estado terminal se fija con actualización condicional desde el estado esperado. **Reposición**: expirar sin activar o anular verificablemente inserta `ticket_repuesto` con `repone_asiento_id` **único** (como máximo una vez) y restituye **en la fuente y periodo originales** (el `dia_utc` original, aunque ya sea otro día: jamás se acredita al periodo actual; un bono ya caducado no repone). Expirar **tras activar** consume la reserva (`expirado_activado`). **TTL**: `tickets.purgar_en` se escribe solo al pasar a terminal (+35 d), de modo que la purga nunca precede la transición. **Dónde.** `tickets`, `ledger_uso`, `cuotas_dia`, `recompensas`, `creditos`. **Aceptación.** CT-TK-6..CT-TK-15.

### H-05 · Claims y vigencias del lease (alto)
**Resolución.** Dos autorizaciones separadas: **ticket en línea** (autoriza activar activos y generar con conexión) y **lease firmado** (autoriza generar sin conexión en un dispositivo concreto). Claims, fórmula de `exp`, una sola gracia, tope de 35 días, banner, rechazo explícito tras reconectar y alcance offline por fuente: §4.4. La prueba de posesión de cada petición está ligada a método, destino, cuerpo, operación y vigencia (§3.3). `llave_lease_hash` y `bundle_max` fijan el rango de bundles que el cliente puede aplicar. **Dónde.** `licencias`, `lista_revocacion`; `POST /v1/licencia/renovar`. **Aceptación.** CT-LS-1..CT-LS-9.

### H-06 · Telemetría DD-10 con retención ejecutable (alto)
**Resolución.**
- **Máscara v1** (`mascara_v = 1`, 6 bits; posiciones fijas) [PD-8, verificar contra C1b y 19 RE-17]: bit0 `sig_invalid` (firma minisign del manifiesto o del paquete P1 no verifica), bit1 `pack_hash_mismatch`, bit2 `debugger_seen`, bit3 `dyld_env`, bit4 `clock_tamper`, bit5 `unsigned_build` (build o hash **fuera del manifiesto oficial** firmado con minisign; con DD-14 no significa «sin firma de código»).
- **Colección efímera `integridad_obs`** con TTL en `purgar_en = observada_en + 90 d`, más `instalaciones.integridad_ultima` y su equivalente en dispositivos con `observada_en` y `expira_en`. Un job diario hace `$unset` del campo vencido.
- **Aplicar el vencimiento en lectura**: la función `leer_integridad` devuelve `desconocido` si `ahora > expira_en` o no hay dato, aunque la purga física del TTL sea posterior (Mongo purga con retraso [PREVIO]). Tres valores: `ok` (máscara 0 y build en manifiesto), `fallo`, `desconocido`; **ausencia o caducidad nunca equivalen a fallo**.
- **Afirmación del cliente vs evidencia del servidor** (`origen`): los bits que el servidor mide por sí mismo (build fuera de la lista blanca, hash que no coincide, reloj) son evidencia; el resto es afirmación. Una baja nunca se apoya solo en integridad (18 §10.9).
- **Copias**: las copias de seguridad rotan en ≤ 35 días o excluyen estos campos [PD-9].
**Dónde.** `integridad_obs`, `instalaciones`, `bajas`. **Aceptación.** CT-TM-1..CT-TM-6.

### H-07 · Vincular instalación → cuenta sin duplicar usos ni canjes (alto) [PD-4]
**Resolución: fusión atómica en `POST /v1/app/token`.** Precondiciones: code de un uso y PKCE correctos, posesión de la clave de la instalación, sesión web que aprobó el consentimiento, máximo 3 dispositivos. En **una transacción**:
1. `vinculos_app` único activo por instalación; `instalaciones.cuenta_id` se fija solo si es nulo (misma cuenta: idempotente; otra cuenta: 409 hasta desvincular).
2. **Canjes**: los canjes de la instalación **no se mueven**: se les añade `invitado_cuenta_id`. Si la cuenta no tenía canje de ese tipo, queda `fusion = heredado_a_cuenta`; si ya lo tenía, el de la instalación queda `conflicto_cuenta_ya_tiene` y **sus premios no migran**. Dos índices únicos (`{invitado_tipo, invitado_id, tipo}` y `{invitado_cuenta_id, tipo}`) impiden canjear de nuevo desde cualquiera de los dos sujetos.
3. **Recompensas** pendientes o activas (pases, días premium, videos extra) migran **una sola vez** a la cuenta con su `caduca_en` original (`migrada_de_id` único; `instalaciones.migracion` marca el destino: revincular a otra cuenta no vuelve a migrar).
4. **Contadores del día UTC**: `cuotas_dia(cuenta, hoy).videos += cuotas_dia(instalacion, hoy).videos` (suma, no duplicación; historia no se reescribe). El ledger es append-only: se añade un asiento `migracion`.
5. **Tickets abiertos** de la instalación siguen válidos (firmados con el `sub` antiguo) y cierran contra su fuente original; los nuevos usan la cuenta.
6. **Derechos anónimos activos** (pase, 3 días premium) migran con su expiración.
7. **Código de referido**: el de la instalación se retira (`activo = false`, `redirige_a` el de la cuenta); los canjes que lleguen con el código viejo se atribuyen a la cuenta.
- **Aporte al ciclo del referente**: solo cuenta un canje cuyo invitado tiene un **ticket de video `completado` en servidor** (`canjes.ticket_prueba_id`); los recibos de lease no cuentan hasta que haya uno (Q24 sigue abierta para la huella de pago).
- **Hash de IP compartido** (hogares, CGNAT): **no es prueba de abuso**. El invitado conserva su recompensa; solo se retiene el aporte al referente (`motivo_no_cuenta = hash_compartido`, estado `en_revision`) y `GET /v1/referidos/estado` lo comunica en `avisos`. Como la sal de referidos rota cada semana, solo compara dentro de la misma semana.
**Dónde.** `vinculos_app`, `canjes`, `recompensas`, `cuotas_dia`, `codigos_referido`, `ledger_uso`; `POST /v1/app/token`. **Aceptación.** CT-VN-1..CT-VN-9.

### H-08 · Aceptación y eliminación de instalaciones (alto)
**Resolución.**
- **Alta** (`POST /v1/instalaciones`): una transacción inserta instalación, una fila `aceptaciones` por documento vigente de `obligatorio_en = instalacion` (**`mayoria_edad` como documento separado**, sin IP) y la licencia. Sin aceptaciones vigentes exactas → 422. Mismo `install_id` y misma clave → 200 `creada = false` con la misma licencia; otra clave → 409 `clave_discordante`; instalación eliminada → 410 `instalacion_eliminada` (la identidad **no se revive**: el cliente genera otro `install_id`). Alta y renovación son endpoints distintos.
- **Eliminar** (`DELETE /v1/instalaciones/{id}`, firmado): transacción que marca `eliminada`, anula tickets abiertos sin reponer cuota (el sujeto desaparece), revoca licencias y vínculos, borra contadores y canjes pendientes y escribe la **lápida** `instalacion_eliminada` en `aceptaciones` con `ctx.clave_publica_hash` y el hash de un token de constancia. Devuelve un **recibo firmado** con el hash de cabeza de la cadena y el token (visible una vez).
- **Constancia posterior** (`POST /v1/constancias`): se autentica con el token del recibo **o** con una firma de la clave anterior cuyo hash coincide con la lápida. Retención de la evidencia: la de 05 (5 años tras el cierre [J]).
- **Cinco altas** son el límite de **altas nuevas** por HMAC de IP y día UTC; no limitan reintentos idempotentes. La cifra de «20 videos» es ilustrativa y excluye instalaciones previas, bonos y cambios de red.
**Dónde.** `instalaciones`, `aceptaciones`, `senales_tmp`. **Aceptación.** CT-AC-1..CT-AC-8.

### H-09 · Respuestas uniformes del login (alto)
**Resolución.**
- **Precedencia**: (1) límite de **red** por HMAC de IP, evaluado **antes** de cualquier consulta de cuenta, es el único que produce `429 + Retry-After` (depende solo del tráfico de esa red, no revela cuentas); (2) todo lo demás —cuenta inexistente, bloqueada, límite por cuenta o por par cuenta/red, CAPTCHA por cuenta— **no cambia nada visible**: mismo estado, cuerpo (`LoginDesafio` con `desafio_id` opaco), cabeceras y latencia (hash ficticio y correo asíncrono; latencia piso configurable). La decisión de pedir CAPTCHA se basa solo en contadores de red y en el modo global «bajo ataque».
- Los límites viven en `senales_tmp` y sobreviven a reinicios.
- ADM-05 (factor independiente del correo) rige `/v1/admin/*` y se incluye en los criterios de X1; el cambio de contraseña, de correo o de A2F **revoca todas las sesiones web y todos los vínculos de la app**.
- El correo es un **desafío de acceso**, sin atribuirle garantía AAL2 [VERIFICADO pages.nist.gov/800-63-4/sp800-63b.html según doc 20]. El **alta anónima** de instalación es otro contrato: autentica posesión de clave y no requiere cuenta.
**Dónde.** `/v1/web/*`, `senales_tmp`, `cuentas`. **Aceptación.** CT-LG-1..CT-LG-8.

### H-10 · Portabilidad (X6) - fuera de C1a
El contrato no depende de plataforma: toda ruta de datos es del cliente. Requisito heredado: C1b y C5 no deben asumir `PATH` con `:` ni procesos Unix en los vectores de prueba. Sin criterio de aceptación propio aquí.

### H-11 · Mongo, backup y restauración (crítico para X3)
**Resolución.** Replica set de **un miembro** durante el host único; transacciones obligatorias (§H-04). Fuente durable de lápidas y revocaciones: un **journal externo append-only** (almacenamiento con bloqueo de objetos, credenciales de solo-añadir) donde se espeja cada `revocaciones`, lápida de `aceptaciones`, reembolso `exitoso` y `eventos_webhook` aplicado, con su marca de tiempo. **Restauración**: (1) restaurar en entorno aislado; (2) reaplicar del journal todo lo posterior a `backup_ts`; (3) arrancar en `modo_restauracion` (no se emiten tickets ni leases); (4) correr la reconciliación completa (H-01); (5) publicar `rev_epoch = max + 1`; (6) reabrir. RPO 24 h y RTO 2 h son propuestas de doc 20 [ESTIMACIÓN]. **Dónde.** `revocaciones`, `aceptaciones`, `eventos_webhook`, `/readyz`. **Aceptación.** CT-RS-1, CT-RS-2.

### H-12 · Firma de código (reemplazado por DD-14)
**Resolución.** Con DD-14 desaparece la firma de código de la app y con ella la dependencia entre cobro y firma que H-12 temía: no hay checklist de firma que pueda leerse como permiso para cobrar. La integridad descansa en: lista blanca de `build_id` y `min_version` (servidor), SHA-256 publicado, **minisign** del manifiesto y del paquete P1, y la bandera `unsigned_build` (H-06). Riesgo aceptado y explícito: un instalador troyanizado es indistinguible para el usuario; se compensa con que la app **jamás** pide contraseña ni pago, con el canal único y con la página «verificar mi descarga». Las credenciales de Stripe en modo prueba y producción son entornos separados. **Aceptación.** CT-TM-6 y CT-IN-3.

### H-13 · Autorización por herramienta MCP con tickets (alto)
**Resolución.** El ámbito de arranque de stdio acota la sesión; **cada acción sensible vuelve a validar** identidad y ámbito sobre el objeto. Una **aprobación** nace de la UI de confianza (nunca de texto del modelo) y liga: principal, acción, ámbito, `accion_hash` (SHA-256 del JSON canónico de los argumentos), `proyecto_ref`, nonce y vencimiento ≤ 120 s; se **consume atómicamente antes del efecto** (comparar-y-borrar). Sin canal de aprobación disponible, la acción se rechaza. `structuredContent` es dato no confiable aunque valide contra el esquema. Los tickets en la nube llevan `accion_hash` y `aprobacion_hash` (auditoría, no entran en `FTK1`).

| Herramienta | Clase | Ámbito | Se valida sobre el objeto | Ticket | Aprobación fuera de banda |
|---|---|---|---|---|---|
| `list_projects`, `get_project_status`, `get_job`, `read_script`, `list_scenes`, `list_voices`, `get_scene_preview`, `list_scene_templates` | R | read | `project_id`/`job_id` pertenece a la sesión | no | no |
| `create_project`, `write_script`, `define_beats`, `submit_scene_spec`, `cancel_job` | W | write | propiedad + `expected_version` | no | no |
| `approve_script` | W | write | propiedad | no | opcional (`auto_approve_script`) |
| `validate_scene` | W/C | write | propiedad (la modalidad `full` es costosa local) | no | no |
| `capture_scene_png`, `generate_voice` | C | cost | propiedad; voz clonada: consentimiento (LOC-09) | no (CPU local) | no |
| `regenerate_scene` | C | cost | propiedad + ticket `video` padre | **`regen`** hijo | no |
| `run_stage` | C | cost | propiedad; etapa con P1 | **`video`** (reutiliza el vigente) | no |
| `run_all` | C | cost | propiedad | **`video`** | **sí**, primera ejecución del proyecto |
| `assemble_video` | C | cost | propiedad | `video` vigente (lo emite si falta) | no |
| `export_project` | E | cost | propiedad + destino bajo `data/exports/` | no | sí si el destino es otro |
| `reopen_from` | D | write | propiedad | no | sí si invalida más de N etapas |
| `delete_project` | D | write | propiedad | no | **siempre** |

**Dónde.** `tickets.accion_hash`, `tickets.aprobacion_hash`, OpenAPI `TicketSolicitud`. **Aceptación.** CT-MCP-1..CT-MCP-7.

### H-14 · Consentimiento, importe final y aviso de renovación (alto)
**Resolución.**
- **Aceptación ≠ aviso informativo**: seis casillas de aceptación (`terminos`, `contrato_licencia`, `uso_aceptable`, `reembolsos_bajas`, `renovacion_automatica`, y `ejecucion_inmediata` solo donde la ley lo permita) y **privacidad informativa sin casilla**. Textos ES/EN parametrizados por oferta (`oferta_id`).
- **El registro se liga al intento**: filas `aceptaciones` con `ctx.intento_id` y, en `renovacion_automatica`, `ctx = {oferta_id, plan, importe_visible_minor, moneda, periodicidad, fecha_primer_cobro, fecha_renovacion, impuestos, cupon, descriptor, sha256_texto_mostrado, intento_id}`. Sin ellas no se crea el Checkout.
- **Importe final**: el precio visible se configura con impuestos incluidos donde Stripe Tax lo permita; cuando no, el texto de la casilla declara «más impuestos» y el importe definitivo aparece en la página de Checkout antes de pagar. Tras el pago, `facturas.total_minor` se compara con `importe_visible_minor`; una diferencia marca `intentos_pago.discrepancia_importe`, alerta, y activa la ruta de reembolso `legal` si no hay aceptación del importe real [PD-10].
- **Confirmación conservable**: `GET /v1/suscripciones/confirmacion/{intento}` (firmada) y correo, con importe final, impuestos, descuento, fecha de renovación y descriptor; se registra `pago_confirmado`.
- **Aviso por ciclo**: `suscripciones.proximo_aviso {ciclo, programado_para, estado, monto_minor, moneda, version_texto, mensaje_id, enviado_en}`; mensual −7 d, anual −30 d (mínimo legal en México: 5 días naturales; California 15-45 días en contratos iniciales de al menos un año: **a revisar con abogado**). Filas `aceptaciones` `aviso_renovacion_enviado|rebotado|visto`. **Falla o rebote**: la renovación se aplaza (`renovacion_diferida = true`, `pause_collection` en el proveedor) hasta que el aviso se entregue o se muestre en la web/app [PD-11].
**Dónde.** `aceptaciones`, `intentos_pago`, `suscripciones`, `facturas`. **Aceptación.** CT-CO-1..CT-CO-7.

### H-15 · Rutas de reembolso (alto)
| Ruta | Elegibilidad | Efecto |
|---|---|---|
| `garantia_7d` | Primer cobro, ≤ 7 d naturales, una por huella de pago (índice único parcial) | Total, `extingue_derecho = true`; automática |
| `discrecional_anual` | Anual, días 8-30, una vez; aprueba una persona | `P×(365−d)/365 − comisión`, extingue |
| `renovacion_olvidada_anual` | **Deshabilitada por defecto** [PD-12]. Si se aprueba: renovación anual de menos de N días y **sin tickets completados** ni recibos sincronizados desde la renovación; si el cliente pudo usar lease offline, la solicitud espera hasta 7 días a que se sincronicen recibos | Total, extingue |
| `legal` | Cobro no autorizado, duplicado, renovación sin aviso, no entrega; **independiente** de la huella de pago y de la oferta voluntaria | Total o prorrata; `base = legal` |
| `falla` | Falla grave atribuible (48 h seguidas o 3 veces) | Proporcional |
| `menor` | Cuenta de menor: **prioridad sobre la escala de piratería**, no es sanción | Suspende cobros futuros, devuelve **al pagador por el medio original** |
| `cierre_cuenta` | Saga de borrado/cierre | Cancela la suscripción **antes** de borrar; reembolsa lo proporcional; conserva solo `reembolsos` con `pago_ref` y `retener_hasta` fiscal; reconcilia tras borrar |
Reglas comunes: `reembolsos.idem` único; el reembolso se pide al proveedor con clave de idempotencia; `comision_retenida_minor` se registra (Stripe no devuelve su comisión); cuentas e instalaciones **sin correo** quedan cubiertas porque la ruta se ancla en la factura/cargo, no en el correo. La etiqueta comercial de «siete días» se valida con abogado frente a LFPC arts. 56 y 77 (doc 20). **Dónde.** `reembolsos`, `POST /v1/suscripciones/reembolso`, `POST /v1/admin/reembolsos/{id}/decision`. **Aceptación.** CT-RF-1..CT-RF-8.

### H-16 · Cuenta elegible y economía (alto)
**Resolución en el contrato.** Interfaz `ProveedorPago` con **capacidades verificables** (`micropagos`, `recurrencia`, `reembolso`, `divisa`) y una lista `metodos_pago_habilitados` con `card` (Stripe) y, **desde DD-16**, `paypal` (PayPal Subscriptions): OXXO no se ofrece (no admite recurrencia ni reembolso nativo y excluye el MCC 6538). `paypal` se publica solo con el `webhook_id` live configurado y los CT-PP-* en verde (el webhook arranca con `x-habilitado: false`); la tarifa de micropagos **no condiciona** la oferta (solo el neto, doc 21 §1.5). Los importes viven en una tabla `ofertas` versionada por `oferta_id` con moneda y `monto_minor` (no se asume conversión). El recálculo de la economía (tarifas MXN a precios MXN, IVA sobre comisiones, Tax, margen vs flujo de caja) **no es contrato**: es de doc 18 §6 (ver CAMBIOS). **Aceptación.** CT-PV-1..CT-PV-3.

### H-17 · Integración de endpoints (medio) [PD-2]
**Resolución.** CA-3 = **B** y propietario por operación en el OpenAPI (`x-owner`): X1 posee la composición de Cloud, sesiones, alta anónima y registro de dispositivos; X8 el enlace; X2 pagos; **C6** licencias, tickets, referidos, recibos y revocación en el mismo servicio. C1 define I/O y modelos; C2/C3 son dominio puro. Cadena de integración: `C1 + base X1 → C6 → C5 E2E`. Un **arranque integrado** ejecuta alta → licencia → vinculación → pago de prueba → ticket → activación → cierre, y por separado pago, reembolso y canje. Si se elige A, `x-owner: C6` pasa a «módulo de licencias de X1». **Aceptación.** CT-IN-1, CT-IN-2.

### H-18 · Unidades de créditos web (medio)
**Resolución.** Unidad de almacenamiento: **semicrédito** entero (1 crédito = 2): `low = 2`, `medium = 3`, `high = 4`; tope premium web **80 semicréditos (40 créditos)** por ventana. Ventana = mes calendario UTC anclado en `periodo_inicio` de la factura pagada (día clamped al fin de mes; 30 o 31 días no cambian el tope, porque el tope es en créditos). Como cada esfuerzo pesa en créditos, **el peor caso es 40 créditos sea cual sea la mezcla** (≈ USD 1.10 al costo de 18 §6.6 [ESTIMACIÓN]); no hay tope de videos diarios para premium web y la opción C de 6 videos/día no se adopta. Reserva al emitir, consumo al completar, reposición una vez si expira sin activar (misma regla que H-04). La cola de **10 usuarios activos** se mide aparte de la población mensual (configuración operativa de Fase W). El premium **local** no toca `creditos`. Gratis web: 1 video/día **dentro** del total de 4 (Q-01). **Dónde.** `creditos`, `cuotas_dia.creditos_web_semi`, `GET /v1/creditos/estado`. **Aceptación.** CT-CR-1..CT-CR-5.

### H-19 · UTC y numeración Q (medio)
**Resolución.** UTC en cuotas, activación y vencimiento de pases (`recompensas.dia_activacion_utc`), topes de referidos por mes UTC y ventanas de créditos; la zona local solo convierte para mostrar. Numeración Q: **Q-01..Q-09** C2; **Q-10** (altas por hash/día) **X1**; **Q-11** (lease offline) **C1/C4b/C5**; **Q-12** (sin topes premium) C2/C6. Con la Fase W habilitada, el límite gratis web se prueba como subconjunto del total diario. **Aceptación.** CT-UT-1..CT-UT-5.

### H-20 · PayPal como segundo proveedor (DD-16)
**Decisión.** PayPal es el **segundo método de pago** además de Stripe y su cuenta de PayPal es donde deben llegar los pagos. **Un enlace público tipo PayPal.me o un botón de pago único NO sirve** para la suscripción: no es recurrente y no permite saber qué cuenta o instalación pagó. La integración correcta es **PayPal Subscriptions** (Catalog Products, Billing Plans y Subscriptions por API REST con las credenciales de una cuenta PayPal **Business** del dueño), con aprobación del usuario en PayPal, webhooks verificados y el mismo flujo de DD-13: la app abre el navegador en `https://ferimenty.com`, el usuario elige «Pagar con PayPal» en la sección de suscripción, la web crea la suscripción por API (`custom_id = intento_id`) y redirige al enlace `approve`, el webhook confirma, la web muestra la confirmación y la app solo consulta (§10.10 del doc 18).

**Un solo estado de dominio.** `suscripciones`, `facturas`, `reembolsos`, `disputas` y `eventos_webhook` llevan `proveedor` e IDs externos únicos por proveedor; `derechos = f(estado)` (§4) no conoce al proveedor. Mapeo de estados y eventos: [`cloud-state-machines.md` §7](cloud-state-machines.md#7-paypal-subscriptions-mapeo-al-estado-de-dominio).

**Reglas propias de PayPal.**
1. **Un pago aprobado no es un derecho**: `ACTIVE` sin una transacción cobrada (`PAYMENT.SALE.COMPLETED` releída en la lista de transacciones) no crea fuente (P5). La página de retorno no confirma nada.
2. **Entrega** al menos una vez, duplicada y sin orden garantizado; reintentos de PayPal hasta 25 veces en 3 días [VERIFICADO developer.paypal.com/invoicing/troubleshooting, 2026-11-20, vía buscador]. Verificación fail-closed con `POST /v1/notifications/verify-webhook-signature` [VERIFICADO developer.paypal.com/api/webhooks/v1/verify-webhook-signature-post, 2026-11-20, vía buscador]; verificación local (CRC32, certificado de `PAYPAL-CERT-URL` en host `*.paypal.com`) solo como mejora posterior [SECUNDARIO].
3. **Cancelar** en PayPal es inmediato e irreversible en el proveedor [SECUNDARIO: documentación de Braintree y guías]: el dominio conserva el acceso hasta `periodo_actual_fin` de la última factura pagada y marca `cancel_at_period_end = true`. Reactivar = suscripción nueva.
4. **Sin cupones** en Subscriptions [VERIFICADO negativo: la documentación oficial leída el 2026-11-20 solo ofrece ciclos de prueba con precio propio y `revise` con cambio de plan o precio, que **exige el consentimiento del comprador**]. El cupón 30 %/40 % del referido se aplica a PayPal como `cupones.forma = dias_credito` (30 % de un mensual ≈ 9 días; 40 % ≈ 12; anual 30 % ≈ 110, 40 % ≈ 146) [PD-13]; alternativa: reembolso parcial tras el cobro como compensación (P4, cuesta la comisión).
5. **Cambio de plan o de proveedor sin doble cobro**: se cancela primero la anterior (Stripe: `cancel_at_period_end`; PayPal: cancelación) y solo cuando el proveedor confirma se crea la **sucesora** con `sucede_a` y arranque en `periodo_fin` (PayPal `start_time`; Stripe `billing_cycle_anchor`) [no verificado en sandbox: X2b]. El índice único de `suscripciones{cuenta_id}` excluye las que ya tienen `cancel_at_period_end = true`; mientras exista una sucesora no se puede «des-cancelar» la anterior. Los derechos suman las dos fuentes por unión (P8 no aplica: son fuentes de suscripción con periodos contiguos, sin solaparse).
6. **Privacidad**: solo se guardan `paypal_subscription_id`, `paypal_plan_id`, ids de transacción, reembolso y disputa, y `huella_pagador_hmac` (HMAC del `payer_id` con la clave del servicio, para la garantía de 7 días y el antifraude). **No se guarda el correo, el nombre ni la dirección** que PayPal devuelve en `subscriber` [VERIFICADO developer.paypal.com/api/subscriptions/v1/subscriptions-get, 2026-11-20, vía buscador: devuelve `email_address`, `payer_id`, `name`, `shipping_address`].
7. **Reembolsos**: `POST /v2/payments/captures/{id}/refund` (total: cuerpo vacío; parcial: `amount`), dentro de 180 días [VERIFICADO developer.paypal.com/checkout/refund-payment, 2026-11-20, vía buscador]; `idem` determinista como `PayPal-Request-Id`. Si PayPal devuelve parte de su comisión no está verificado para México: se modela como comisión retenida (peor caso).
8. **Disputas**: eventos `CUSTOMER.DISPUTE.*`; la API `GET /v1/customer/disputes` lista y detalla (`dispute_life_cycle_stage` INQUIRY, CHARGEBACK, PRE_ARBITRATION, ARBITRATION) [VERIFICADO developer.paypal.com/api/customer-disputes/v1, 2026-11-20, vía buscador]. La protección al vendedor excluye casi siempre bienes digitales [SECUNDARIO]: se asume que se pierden salvo evidencia fuerte (registros de uso). PayPal puede retener fondos [SECUNDARIO]; no afecta a derechos, sí al flujo de caja (doc 21 §1.5).
9. **Reconciliación** completa de PayPal (nocturna y a demanda): suscripciones propias, transacciones por rangos, reembolsos y disputas abiertas y eventos perdidos (`GET /v1/notifications/webhooks-events` con reenvío). Un evento de PayPal nunca se acepta sin releer el objeto.
10. **Entornos**: sandbox y live son aplicaciones REST distintas con credenciales y `webhook_id` distintos; el simulador de webhooks del panel **no** firma como el real [SECUNDARIO]: la firma se prueba con transacciones sandbox reales.

**Dónde.** `suscripciones` (`proveedor = paypal`), `facturas`, `reembolsos`, `disputas`, `eventos_webhook`, `intentos_pago.proveedor_ref`, `cupones.forma = dias_credito`; `POST /v1/suscripciones/checkout` (`proveedor`), `GET /v1/suscripciones/paypal/retorno|cancelacion`, `POST /v1/suscripciones/cancelar`, `POST /v1/webhooks/paypal`. **Aceptación.** CT-PP-1..CT-PP-16 y CT-WH-8.

## 7. Orden de congelación
C1a (este contrato) → X5 revisa → dueño decide PD-1..PD-12 → C1b alinea nombres/bits → X1/X8/X2/C6 implementan contra el OpenAPI y los esquemas → C7 ejecuta [`CLOUD-PRUEBAS-ACEPTACION.md`](CLOUD-PRUEBAS-ACEPTACION.md) en modo de prueba. Producción de cobro: un cobro real no se abre mientras `CT-WH-*`, `CT-DR-*` y `CT-CO-*` no pasen en modo prueba.

## 8. Decisiones pendientes del dueño

| ID | Propuesta | Si cambia |
|---|---|---|
| PD-13 | Cupón 30/40 % de referidos en PayPal = días de crédito (`dias_credito`); no hay descuento nativo en Subscriptions | Alternativa: reembolso parcial tras el cobro (compensación P4, pierde la comisión) |
| PD-14 | Cambio de plan o de proveedor = cancelar la anterior y crear una sucesora que arranca al fin del periodo | Alternativa: `revise` con aprobación del comprador (solo PayPal, sin cambio de proveedor) |
| PD-1 | CA-1 = A | B parte el bundle o entrega llaves sin ticket: rehacer §H-03 y `pasos_p1` |
| PD-2 | CA-3 = B | A: `x-owner` C6 → X1; sin otros cambios |
| PD-3 | CA-4: 15 min / 12 h | Solo cambia el plazo (constantes `ACTIVATE_WINDOW_SECS`/`CLOSE_WINDOW_SECS`) y `FTK1.activar_hasta` |
| PD-4 | Q24: conservar `huella_tarjeta_hmac` | Quitar el campo, el índice `garantia_7d` por huella y la señal `mismo_pago` |
| PD-5 | Lease de 7 días para cuentas de riesgo | Una constante |
| PD-6 | Pase/días promocionales solo en línea (sin offline) | Añadir `offline` al alcance de esas fuentes |
| PD-7 | `regen` hasta 72 h tras `completado` | Constante |
| PD-8 | Posiciones de bits de la máscara v1 | **Alineado con el crate** (`integrity.rs`, pruebas de posiciones); solo queda que el dueño las confirme: cambiar una posición exige `mascara_v = 2` |
| PD-9 | Backups ≤ 35 d o sin campos de integridad | Subir/bajar retención |
| PD-10 | Impuestos incluidos; discrepancia → ruta `legal` | Ajusta texto y alerta |
| PD-11 | Rebote del aviso aplaza la renovación | Alternativa: seguir cobrando y reembolsar |
| PD-12 | `renovacion_olvidada_anual` deshabilitada | Habilitar exige definir N y la actividad que la invalida |

## 9. Verificación y límites
- Verificado hoy: el OpenAPI valida con `npx @redocly/cli@1.34.0 lint` (1 aviso de estilo: la operación que responde 303 no tiene 2xx); los esquemas y 164 ejemplos pasan `python3 -I check_schemas.py`.
- **No verificado**: la versión mínima de Mongo que admite `$in` en índices parciales (la página lo lista sin versión [VERIFICADO mongodb.com/docs/manual/core/index-partial, 2026-11-20]); el comportamiento real de transacciones en un replica set de un miembro bajo carga; las posiciones de bit de C1b; criterios legales (LFPC, California, ROSCA) y de PayPal/OXXO (doc 20); ningún texto se probó con Stripe en modo prueba (X2). Los valores numéricos de plazos y límites son **[D]/[ESTIMACIÓN]** calibrables.

- **PayPal (DD-16), no verificado:** disponibilidad de Subscriptions y de monedas USD/MXN para una cuenta Business mexicana; tarifa de micropagos y aprobación; comisión devuelta en reembolsos; `start_time` futuro para la sucesora; retención de fondos; comisión de disputa en México. Se confirman con la cuenta del dueño y en sandbox (acciones previas del doc 18).
