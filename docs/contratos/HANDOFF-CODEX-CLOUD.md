# HANDOFF-CODEX-CLOUD: entrega del Cloud Contract v1 provisional a Codex y a Claude

Fecha: 2026-11-20. Alcance: lo que quedó **congelado como Cloud Contract v1 provisional**, lo que sigue abierto, el orden de lectura y las tareas de Codex (X1, X2, X3, X6, X7, X8, W1, W3) y de Claude (C2/C3, C4, C5), con criterios de salida verificables. "Provisional" significa: se implementa contra esto, pero cualquier PD-n que el dueño cambie reabre solo lo indicado en [`CLOUD-C1.md` §8](CLOUD-C1.md#8-decisiones-pendientes-del-dueño). Nada de aquí autoriza cobrar: un cobro real no se abre mientras `CT-WH-*`, `CT-DR-*` y `CT-CO-*` no pasen en modo prueba.

## 1. Qué quedó CONGELADO (Cloud Contract v1 provisional)

| Área | Fuente de verdad | Congelado |
|---|---|---|
| Bytes y criptografía de licencias | [`LICENCIAS-FORMATOS.md`](LICENCIAS-FORMATOS.md) y `crates/ferimenty-licensing` | Sobre `MAGIC.kid.b64url(carga).b64url(firma)` con JSON canónico solo con enteros; Ed25519 con `verify_strict`; documentos FRL1, FTK1, FTA1, FRV1, FKS1, FPP1; claims y nombres del código; evaluación de licencia y sus 10 estados; ciclo del ticket; motor de cuotas Q-01..Q-12; máscara de integridad v1 (6 bits) |
| Vectores | `crates/ferimenty-licensing/tests/vectors/*.json` | Claves de **prueba públicas** y resultados esperados; `vectors_are_up_to_date` los regenera de forma determinista. Cambiar un byte exige `FERIMENTY_UPDATE_VECTORS=1` y una nota de versión |
| API | [`cloud-api.openapi.yaml`](cloud-api.openapi.yaml) | 61 operaciones, `x-owner` y `x-rate-limit` por operación, errores `application/problem+json` con `code` estable, tokens opacos con patrón `MAGIC.kid.carga.firma`, prueba de posesión FPP1 en `Ferimenty-Signature`, `fta1` en la activación, `frv1` en la lista de revocación, `GET /v1/claves` (FKS1) |
| Datos | [`cloud-mongo-schemas/`](cloud-mongo-schemas/) | 29 `$jsonSchema`, índices, TTL y ejemplos válidos e inválidos; transacciones obligatorias (replica set de un miembro) |
| Reglas | [`CLOUD-C1.md`](CLOUD-C1.md) §3-§6 | Idempotencia por `Ferimenty-Operation`; derechos como función pura con precedencia P1..P8; webhooks como trabajo durable; commit atómico de ledger y reserva; reposición una sola vez en fuente y periodo originales; respuestas uniformes del login; fusión instalación → cuenta; rutas de reembolso; semicréditos; día UTC |
| Estados y pruebas | [`cloud-state-machines.md`](cloud-state-machines.md), [`CLOUD-PRUEBAS-ACEPTACION.md`](CLOUD-PRUEBAS-ACEPTACION.md) | Máquinas de webhook, ticket, reembolso, canje y vínculo; casos CT-* con trazabilidad hallazgo → prueba |
| Valores del crate | `license.rs`, `ticket.rs` | Gratis `exp ≤ iat + 48 h` y gracia sin red hasta `iat + 72 h`; premium `exp = min(lease.fuente_hasta + gracia_dias·86400, iat + 35 d)`, una sola gracia de 3 días; banner a 4 días del menor entre `premium_hasta` y `exp`; ticket: activar en 15 min, cerrar en 12 h (constantes `ACTIVATE_WINDOW_SECS`, `CLOSE_WINDOW_SECS`); FPP1: ventana ≤ 240 s, tolerancia 120 s; pase y referido `exp ≤ iat + 48 h` |
| DD-14 | docs 18, 19, 21 | No hay firma de código; integridad por servidor (`build_id`, `min_version`), SHA-256 publicado y minisign del manifiesto |

## 2. Qué queda ABIERTO (decide el dueño; nada de esto está decidido)

| ID | Propuesta en el contrato | Efecto si cambia |
|---|---|---|
| PD-1 / CA-1 | A: un ticket `video` por proyecto, al primer paso con P1 | B parte el bundle o entrega llaves sin ticket |
| PD-2 / CA-3 | B: C6 (licencias, tickets, referidos, revocación) en el mismo servicio | A: `x-owner: C6` pasa a X1 |
| PD-3 / CA-4 | 15 min para activar y 12 h para cerrar | Cambian dos constantes y `FTK1.activar_hasta` |
| PD-4 / Q24 | Conservar `huella_tarjeta_hmac` | Quitar el campo, el índice de `garantia_7d` y la señal `mismo_pago` |
| PD-5 | Lease de 7 días para cuentas de riesgo | Una constante |
| PD-6 | Pase y referido solo en línea (sin offline) | Añadir `generacion_offline` por fuente y quitar el tope de 48 h |
| PD-7 | `regen` hasta 72 h tras `completado` | Constante |
| PD-8 | Posiciones de la máscara v1 | Ya alineadas con el crate; cambiar una exige `mascara_v = 2` |
| PD-9 | Copias ≤ 35 d o sin campos de integridad | Retención |
| PD-10 | Impuestos incluidos; discrepancia → ruta `legal` | Texto y alerta |
| PD-11 | Rebote del aviso aplaza la renovación | Alternativa: seguir cobrando y reembolsar |
| PD-12 | `renovacion_olvidada_anual` deshabilitada | Habilitar exige definir N y la actividad que la invalida |

También abiertos fuera de PD: Q12 (custodia de la raíz de claves), Q27 (dominio), criterios legales por revisar con abogado (LFPC, California, ROSCA) y los pendientes técnicos P-1..P-9 de [`CLOUD-C1-PENDIENTES.md`](CLOUD-C1-PENDIENTES.md).

## 3. Acciones previas del dueño (bloquean producción, no el desarrollo)

1. **Dominio oficial** (A0): elegir, comprar y fijar el host; hasta entonces todo usa el marcador `ferimenty.<dominio>` y `api.ferimenty.<dominio>`. Bloquea X7, la publicación de W1/W3, el host fijo compilado en la app y Stripe en producción.
2. **Cuenta Stripe** de México: alta con contador (doc 21 §2), sitio publicado con términos, privacidad y reembolsos, modo prueba y modo producción como entornos separados; sin esto X2 solo corre en modo prueba.
3. **PayPal (DD-16: segundo método de pago; los pagos deben llegar a la cuenta de PayPal del dueño)**: (a) abrir o verificar una cuenta **PayPal Business** (no personal) a nombre del titular y vincular la cuenta bancaria; (b) **solicitar los micropagos** a PayPal (se piden por contacto; aprobación previa; **no verificado** que aplique a México ni su tarifa); (c) en el panel de desarrollador, crear una **app REST** con credenciales **sandbox** y **live** (separadas) y cuentas de prueba (una Business y una personal); (d) confirmar que la cuenta mexicana puede crear Billing Plans y recibir USD y MXN (no verificado); (e) crear los productos y planes (mensual y anual, USD y MXN) o permitir que la web los cree por API; (f) registrar el webhook `https://ferimenty.com/v1/webhooks/paypal` (el host exacto lo fija X7) con los eventos de suscripción, pago y disputa, y guardar el `webhook_id` de cada entorno. Un enlace público tipo PayPal.me o un botón de pago único **no sirve** para la suscripción. El webhook arranca con `x-habilitado: false` hasta que CT-PP-* pasen en sandbox.
4. Decisiones PD-1..PD-14 (§2; PD-13 y PD-14 son de PayPal) y la ceremonia de la **clave raíz** (Q12).
5. Abogado para las rutas de reembolso, el aviso de renovación y la etiqueta de «siete días».

## 4. Orden de lectura

1. Este documento.
2. [`CLOUD-C1.md`](CLOUD-C1.md) completo (reglas, H-01..H-19, §4.4 con la tabla de correspondencia de nombres, §4.5 estados).
3. [`LICENCIAS-FORMATOS.md`](LICENCIAS-FORMATOS.md) y `crates/ferimenty-licensing/src/` (`wire.rs`, `license.rs`, `ticket.rs`, `possession.rs`, `eval.rs`, `lifecycle.rs`, `quota.rs`, `integrity.rs`).
4. [`cloud-api.openapi.yaml`](cloud-api.openapi.yaml) (filtrar por `x-owner` de la tarea) y [`cloud-mongo-schemas/`](cloud-mongo-schemas/) con [`indexes.md`](cloud-mongo-schemas/indexes.md).
5. [`cloud-state-machines.md`](cloud-state-machines.md) y [`CLOUD-PRUEBAS-ACEPTACION.md`](CLOUD-PRUEBAS-ACEPTACION.md).
6. [`CLOUD-C1-PENDIENTES.md`](CLOUD-C1-PENDIENTES.md) y [`CLOUD-C1-CAMBIOS-REQUERIDOS.md`](CLOUD-C1-CAMBIOS-REQUERIDOS.md) (ya aplicado a los docs 05, 06, 18, 19, 20, 21, 22).
7. Docs 18 (§9-§12), 19 (LIC, RE, MCP), 20 (hallazgos), 21 (pagos) y 06 (seguridad) según la tarea.

Regla de conflicto: **el código y los vectores mandan en bytes y nombres**; el OpenAPI y los esquemas mandan en la forma de la API y de los datos; los docs 18-22 son contexto. Si algo discrepa, se corrige el documento y se anota en PENDIENTES, no se redefine el formato en el servicio.

## 5. Prueba de interoperabilidad que Codex debe construir (IOP-1)

Objetivo: demostrar que un verificador **independiente del crate Rust** (Node 20+ con `node:crypto`, sin dependencias de licencias) acepta y rechaza exactamente lo que los vectores dicen. El servicio de X1/C6 usa Rust y Axum (18 §5.1 y 23 §1). Node ejecuta una implementación independiente para probar el contrato sin compartir código de verificación con Rust.

Entradas (solo lectura): `crates/ferimenty-licensing/tests/vectors/{keys,licenses,tickets,revocation,canonical,quota,integrity}.json`.

Criterios de salida verificables:
1. `node --test services/cloud/test/interop.test.mjs` pasa sin red.
2. Implementa el sobre (4 segmentos, `MAGIC` exacto, base64url estricto, firma de 64 B), el mensaje firmado `"ferimenty/<MAGIC>/v1\n<kid>\n" ‖ carga`, la carga canónica (claves ordenadas por unidades UTF-16, sin espacios, solo enteros ≤ 2^53−1, escapes mínimos) y verifica **que reserializar la carga da los mismos bytes** (F-3).
3. Verifica `keyset_token` (FKS1) con la clave pública raíz de `keys.json`, construye el almacén de claves (`active`, `retiring` con `verify_until`, `revoked`) y, para **cada caso** de `licenses.json`, calcula el estado esperado (`Valid`, `ExpiringSoon{days_left}`, `InGrace`, `Expired`, `Revoked`, `ClockTampered`, `UnknownKey`, `BadSignature`, `VersionTooOld`, `RevocationListStale`) con el orden revocación → reloj → versión → lista obsoleta → tiempo.
4. Cubre `tickets.json`: `verify[]` (incluidos `KeyRevoked`, `UnknownCriticalField`, `InvalidClaims`), `lifecycle[]` (un solo consumo, reintento idempotente, reposición una sola vez) y `possession` (FPP1: método, destino, cuerpo, `op_id`, ventana).
5. Cubre `revocation.json` y `canonical.json` (entradas rechazadas incluidas), los escenarios de `quota.json` para los endpoints de emisión y las combinaciones y rechazos de `integrity.json`. `tickets.json` incluye un segundo conjunto FPP1 para destino HTTP literal.
6. 100 % de los casos de los siete archivos ejecutados (el test falla si un archivo trae casos no reconocidos).
7. `scripts/ci.sh` ejecuta primero los vectores Rust con `cargo test --workspace`, después la prueba de Node, y comprueba que no cambiaron los archivos de los vectores (`git diff --exit-code HEAD -- crates/ferimenty-licensing/tests/vectors`).
8. La prueba modifica un byte de firma por token y conserva la clasificación de Rust, incluso cuando la causa anterior a la firma es un sobre de otro formato o una clave desconocida, retirada o revocada. Una comprobación puntual con Rust cubrió también cambios de carga, relleno base64url y segmentos adicionales.

**Estado (2026-11-21).** Implementado en `7df2a71`. Pasaron 99 pruebas Node sobre los seis conjuntos de vectores de solo lectura y tres pruebas Rust de vectores. El entorno y el procedimiento están en la [guía de IOP-1](../../services/cloud/README.md). Este paso completa la comprobación independiente de los vectores disponibles. El [seguimiento P-1/P-2](LICENCIAS-FORMATOS.md#26-prueba-de-posesión-fpp1-h-05) incorpora el constructor y los vectores de destino HTTP, además de los vectores de integridad. El siguiente paso de P-1 es usarlo en el cliente y el adaptador de las peticiones reales.

## 6. Tareas de Codex (X1, X2a, X2b, X3, X6, X7, X8, W1, W3)

Todas dependen de IOP-1 salvo X3 y X6. Cada una se prueba contra los casos CT-* indicados y en **modo de prueba**.

| Tarea | Entregables | Criterio de salida verificable | Depende de |
|---|---|---|---|
| **X1** Cloud: autenticación y sesiones | Servicio con registro, login en dos pasos, sesión `__Host-fsid` con CSRF, recuperación, alta anónima de instalación, registro de dispositivos, aceptaciones, lista W0; **PKCE + loopback** (`/v1/app/autorizaciones`, `/v1/app/token`, renovar, cerrar sesión) y **código de dispositivo** (RFC 8628: `/v1/app/dispositivo/*`, `/v1/web/vincular/*`); **rate limiting** por HMAC de IP y por sujeto con contadores en `senales_tmp`; **bloqueo progresivo y de IP** con respuestas uniformes (H-09); ADM-05 | Pasan CT-LG-1..8, CT-AC-1..8, CT-VN-1..9 y CT-UT; el login devuelve el mismo estado, cuerpo, cabeceras y latencia (piso configurable) para cuenta inexistente, bloqueada o limitada por cuenta; solo el límite de red da 429 con `Retry-After`; los contadores sobreviven a un reinicio; el cambio de contraseña revoca sesiones y vínculos; 5 altas nuevas por IP y día, reintentos idempotentes no cuentan; IOP-1 en verde | OpenAPI y esquemas; IOP-1; X3 mínimo (Mongo con transacciones) |
| **X8** Enlace de la app | Autorización y fusión atómica instalación → cuenta (H-07) en `POST /v1/app/token` | CT-VN-1..9; máximo 3 dispositivos; canjes heredados sin duplicar; recompensas migran una sola vez; `fusion` devuelto | X1 |
| **X2a** Stripe (antes X2) | Checkout y Portal **alojados**; `POST /v1/webhooks/stripe` que verifica `Stripe-Signature` sobre el cuerpo en bruto y **persiste antes de 2xx**; trabajador con lease, backoff y outbox; reconciliación completa; reembolsos por rutas H-15; **disputas**; **cupones 30/40** de referidos; confirmación firmada y aviso de renovación | Pasan CT-WH-1..10, CT-DR-1..11, CT-CO-1..7, CT-RF-1..8 y CT-PV-1..3 con la CLI de Stripe en modo prueba; matar el proceso tras guardar el evento no lo pierde; un evento duplicado o fuera de orden converge al mismo `derechos`; un solo Checkout pagable por cuenta; `success_url` no concede nada; cupones 30/40 emitidos una vez | X1, X8, cuenta Stripe en modo prueba (dueño) |
| **X2b** PayPal Subscriptions (DD-16) | **Puerto `PaymentProvider`** compartido con X2a y **adaptador de PayPal** (`reqwest` + OAuth2 client credentials, sin SDK): crear producto y planes, crear suscripción (`custom_id = intento_id`, `return_url`/`cancel_url` en `https://ferimenty.com/v1/suscripciones/paypal/*`), leer suscripción y transacciones, cancelar, reembolsar (`captures/{id}/refund`, `PayPal-Request-Id` = `idem`), leer disputas; **verificación de firma del webhook** fail-closed (`verify-webhook-signature` con `webhook_id`; local como mejora); `POST /v1/webhooks/paypal` durable (persistir antes de 2xx) y trabajador convergente que relee y mapea con la tabla de `cloud-state-machines.md` §7; **reconciliación** completa de PayPal; cupón como `dias_credito`; sucesora al cambiar de proveedor o plan; **adaptador falso** determinista con eventos duplicados, desordenados y fallos | Pasan CT-PP-1..16 y CT-WH-8 con el **adaptador falso**; los marcados (S) también contra el **sandbox** de PayPal con cuenta Business de prueba; firma inválida rechazada; reentrega idempotente; `derechos` iguales con cualquier orden de eventos; no se guarda correo ni nombre del pagador (revisión del esquema); el interruptor `paypal` solo se enciende con el `webhook_id` live. **No depende de la aprobación de micropagos** (solo cambia el neto) | C1, X8, X2a (puerto y trabajador), W3 (botón «Pagar con PayPal»; ver CAMBIOS-REQUERIDOS-SITIO-PAYPAL.md) y A0 + acciones previas 3 (sandbox: solo la cuenta de prueba) |
| **W1/W3/X7/X8-web** Sitio del dominio oficial | Landing; cuenta; **suscripción**; **referidos**; páginas de consentimiento de vinculación y de código de dispositivo; **páginas legales** (términos, privacidad, reembolsos, uso aceptable); **lista W0** con doble confirmación; marcador `ferimenty.<dominio>` hasta que el dueño compre el dominio | CSP estricta y sin scripts de terceros en las páginas de consentimiento; el idioma ES/EN completo; enlaces legales con la versión vigente y `sha256` del texto; la lista W0 hace doble confirmación y baja; pruebas del skill de calidad web (accesibilidad, SEO, enlaces rotos) en verde; ningún dato de pago pasa por el sitio (Checkout alojado) | X1; A0 para publicar; X2 para suscripción |
| **X3** Despliegue | VPS pequeño con Mongo en replica set de un miembro (o Atlas con transacciones, según la decisión del plan, doc 18 §5.2); secretos, TLS, `/readyz` que falla sin transacciones, backups nocturnos, **journal externo append-only**, restauración con `modo_restauracion`, alertas | Restauración ensayada de extremo a extremo con RPO 24 h y RTO 2 h medidos (CT-RS-1, CT-RS-2); `/readyz` 503 sin replica set; no hay IP en claro en la base (`grep` sobre colecciones) | Decisión de alojamiento (doc 18 §5) |
| **X6** Portabilidad Windows y Linux | El cliente, los vectores y los scripts no asumen `PATH` con `:` ni procesos Unix (H-10); almacén seguro por plataforma; empaquetado sin firma (DD-14) | `cargo test --workspace` y IOP-1 en Windows y Linux; los vectores de FPP1 usan `dest` sin rutas de SO; guía de instalación sin firma comprobada en ambas | Inventario por plataforma (doc 20 §X6) |

## 7. Tareas de Claude

| Tarea | Entregables | Criterio de salida verificable | Depende de |
|---|---|---|---|
| **C2/C3 restantes** | Motor de **referidos** (C3): elegibilidad del canje, estados del canje y del cupón, anti-farmeo, tope por mes UTC, ciclo del referente (30/40); completar los pendientes P-4 y P-5 de CLOUD-C1-PENDIENTES; vectores nuevos de referidos y de máscara (`integrity.json`) | Dominio puro sin IO; `cargo test -p ferimenty-licensing` con vectores regenerables; propiedades (proptest) de un solo premio por canje y de monotonía; IOP-1 cubre los vectores nuevos | Este contrato |
| **C5** Cliente de la app | Abrir el navegador solo a `https://` + host fijo + ruta fija (LIC-21); **loopback** `127.0.0.1` con `state` y PKCE; **código de dispositivo** de respaldo; **polling** de `/v1/app/suscripcion/estado` hasta ver `confirmado`; UI de estados de licencia (`ExpiringSoon`, `InGrace`, `Expired`, `RevocationListStale`, `VersionTooOld`); almacén del SO; FPP1 en cada petición; guardar el recibo `fta1` | E2E con un servidor falso: alta → licencia → vinculación → pago de prueba → ticket → activación → cierre; un `403 licencia_revocada` borra la autorización local aunque `exp` siga vigente; el reloj retrocedido muestra `ClockTampered`; la app nunca pide contraseña ni pago; mensajes hacia el LLM fijos y sin datos de licencia (MCP-12, MCP-18) | C6/X1 con el OpenAPI; IOP-1 |
| **C4** Endurecimiento | C4a: sujeto, derecho y `EntitlementGate` en `ferimenty-app`; C4b: paquete P1 cifrado y llaves por ticket (AES-GCM, sellado X25519, pendiente P-9), verificación minisign del manifiesto, detección RE-11 y envío de la máscara RE-17; revocación y `min_version` | Vectores de sellado y apertura; un build fuera del manifiesto marca `unsigned_build`; ausencia o caducidad de la máscara no es fallo; ninguna baja se apoya solo en integridad | C1b (hecho), C5 |
| **C6** Licencias, tickets y referidos en el servicio (si PD-2 = B) | Adaptador de dominio sobre los módulos puros: `f(estado)`, emisión atómica de tickets, FRL1 con la clave de servicio, FRV1, FKS1; constructor de `dest` (P-1) | CT-TK-1..15, CT-LS-1..9, CT-DR-1..11, CT-CR-1..5 y CT-MCP-1..7 en modo prueba; transacción única en `POST /v1/tickets` | X1, IOP-1 |

## 8. Dependencias

```
Dueño: dominio (A0), cuenta Stripe, cuenta PayPal Business y app REST, PD-n, raíz de claves
      |
C1 (este contrato) -> IOP-1 (Codex) -> X1 -> X8 -> X2a -> X2b (PayPal) -> W3
                          |              \-> C6 (Claude) -> C5 E2E (Claude)
                          \-> X3 (Mongo con transacciones) ; X6 en paralelo
```

Un **arranque integrado** ejecuta alta → licencia → vinculación → pago de prueba → ticket → activación → cierre, y por separado pago, reembolso y canje (CT-IN-1, CT-IN-2). Producción de cobro: no se abre mientras CT-WH, CT-DR y CT-CO no pasen en modo prueba.

## 9. Cómo verificar este traspaso

```
export PATH="/opt/homebrew/opt/rustup/bin:$PATH"; export CARGO_TARGET_DIR=$HOME/.cargo-target-ferimenty; export CARGO_BUILD_JOBS=2
scripts/ci.sh
python3 -I docs/contratos/cloud-mongo-schemas/check_schemas.py
npx --yes @redocly/cli@1.34.0 lint docs/contratos/cloud-api.openapi.yaml   # 1 aviso conocido: la operación 303 no tiene 2xx
python3 -I scripts/check-doc-links.py
```

## 10. PayPal (DD-16): qué puede empezar ya

| Trabajo | ¿Ya? | Condición |
|---|---|---|
| Puerto `PaymentProvider`, adaptador falso de PayPal y mapeo de estados (X2b) | **Sí** | Solo el contrato (OpenAPI, esquemas, `cloud-state-machines.md` §7) |
| Verificación de firma con respuestas simuladas de `verify-webhook-signature` | **Sí** | Ninguna |
| Webhook durable y trabajador convergente de PayPal | **Sí** (con el adaptador falso) | Esqueleto de X2a |
| Pruebas contra el sandbox de PayPal | Tras acciones previas 3(a), 3(c) | Credenciales sandbox y cuentas de prueba del dueño |
| Producción (planes live, webhook live) | No | Cuenta Business verificada, `webhook_id` live, W1 publicado y CT-WH/CT-DR/CT-CO/CT-PP en verde |
| Botón «Pagar con PayPal» y páginas de retorno | Maqueta sí | [`CAMBIOS-REQUERIDOS-SITIO-PAYPAL.md`](CAMBIOS-REQUERIDOS-SITIO-PAYPAL.md) |
