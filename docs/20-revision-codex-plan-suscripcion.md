# 20 - Revisión crítica de suscripción, referidos y protección

## Seguimiento X5 · 2026-11-21

> **IOP-1 completado después de esta revisión.** El servicio Cloud usa Rust con Axum. Node es el verificador independiente y pasó los seis conjuntos de vectores en `7df2a71`. La integración con HTTP/Mongo y los casos CT del servicio conservan sus criterios. [Evidencia y comandos](../services/cloud/README.md)

Revisión de `main` en `9d73bcd` y de los cambios locales de DD-16. La [revisión original](#revisión-original--2026-11-20) conserva las observaciones, prioridades y propuestas de su fecha. Para el trabajo actual rigen las decisiones del dueño, el [contrato provisional C1](contratos/CLOUD-C1.md), su [OpenAPI](contratos/cloud-api.openapi.yaml), los [esquemas Mongo](contratos/cloud-mongo-schemas/) y el [handoff](contratos/HANDOFF-CODEX-CLOUD.md). Los formatos firmados y el dominio puro tienen implementación en [`ferimenty-licensing`](../crates/ferimenty-licensing/). Las pruebas CT del contrato describen lo que debe verificarse en el servicio. En esta revisión se ejecutaron las validaciones locales indicadas abajo.

### Qué cambió en las decisiones y el contrato

- **DD-12/DD-15.** Premium local y MCP carecen de tope de videos o regeneraciones. Los tickets en línea pueden autorizar activos y producir asientos sin descontar. El gratis local conserva 4 videos/día UTC y sus límites de regeneración/esfuerzo. Los 40 créditos de Premium y los pesos 1/1.5/2 corresponden solo a la web. La opción de plan limitado de CA-6 sigue pendiente para Fase W.
- **DD-13.** La cuenta, el pago y la gestión de la suscripción viven en el sitio oficial. La app enlaza por navegador con PKCE y loopback o código de dispositivo, abre la web para pagar y consulta hasta que Cloud confirma. DD-16 fija el nombre `ferimenty.com`. A0/Q27 conserva la verificación del registro y su control por el dueño. X7 confirma los hosts de las rutas públicas y del webhook.
- **DD-14.** La distribución sigue sin firma oficial. La verificación SHA-256, minisign y las actualizaciones firmadas con clave propia se mantienen. DD-9 quedó derogada y la firma oficial dejó de ser una puerta al cobro.
- **DD-16.** PayPal Subscriptions es el segundo método junto a Stripe. El contrato local especifica X2a/X2b, hechos económicos con IDs por proveedor y confirmación durable. El webhook PayPal conserva `x-habilitado: false`. Antes de habilitarlo faltan una cuenta Business mexicana habilitada para recurrencia y monedas objetivo, credenciales y webhook por entorno, y las pruebas CT-PP con adaptador falso y sandbox donde corresponda. La aprobación de micropagos afecta el margen. Los días de crédito del cupón y la suscripción sucesora siguen en PD-13/PD-14. [18 decisiones del dueño](18-plan-suscripcion-referidos-y-proteccion.md#decisiones-del-dueño-2026-11-19) · [Handoff, §10](contratos/HANDOFF-CODEX-CLOUD.md#10-paypal-dd-16-qué-puede-empezar-ya) · [Cambios del sitio por PayPal](contratos/CAMBIOS-REQUERIDOS-SITIO-PAYPAL.md)
- **Congelación provisional.** CA-1 A, CA-3 B y CA-4 de 15 min/12 h son PD-1/PD-2/PD-3. Q24 es PD-4. C1 permite preparar y construir contra esa base provisional. Las resoluciones del dueño determinan la versión definitiva. Q12, A0/Q27, la revisión jurídica y los criterios en modo prueba conservan sus dependencias. El contrato empezó en 58 operaciones y la revisión local de DD-16 contiene 61. [C1 §8](contratos/CLOUD-C1.md#8-decisiones-pendientes-del-dueño) · [Pendientes C1](contratos/CLOUD-C1-PENDIENTES.md)

### Estado de los hallazgos originales

Cada fila refiere al hallazgo del **doc 20**. C1 §6 conserva la numeración hasta H-19 y usa su propio H-20 para PayPal, distinto del H-20 histórico de este informe. Las referencias CT corresponden al [catálogo de aceptación](contratos/CLOUD-PRUEBAS-ACEPTACION.md). [C1 §6](contratos/CLOUD-C1.md#6-resolución-de-hallazgos)

| Hallazgo | Cambio comprobado y criterio pendiente |
| --- | --- |
| H-01 Webhook durable · crítico | **Diseño C1.** Inbox persistido antes del 2xx, reclamo tras caída, clave económica, outbox, reconciliación y un intento pagable por cuenta. X2a/X2b y C7 deben demostrar reentrega, reordenamiento y recuperación con CT-WH y CT-PP. |
| H-02 Derechos frente a suscripción · crítico | **Diseño C1.** P1–P8 separa pago, periodo, disputa, reembolso y suspensión. Falta ejecutar CT-DR en el servicio. PayPal pasa por la misma función y cada evento se imputa a su factura. |
| H-03 Vigencias y consumo del ticket | **Rust probado, servicio pendiente.** FTK1/FTA1, idempotencia y caducidades 15 min/12 h en vectores. Adopción de CA-1/CA-4 provisional. Faltan CT-TK y persistencia concurrente en Cloud. |
| H-04 Ledger y bonos | **Rust parcial y diseño Mongo.** Dominio puro de reservas/reposición y propiedades locales. La transacción entre documentos, el índice de ticket activo y el periodo de crédito original requieren CT-TK/CT-CR en un replica set. Queda P-5. |
| H-05 Lease | **Rust probado, integración pendiente.** Rango de bundles, gracia única, tope pagado de 35 días, evaluador y límite promocional de 48 h. PD-6 conserva el beneficio promocional solo en línea de forma provisional. El sellado de activos, el destino HTTP de FPP1, la reconexión y el lease adaptable necesitan P-1/P-3/P-9 y CT-LS. |
| H-06 Integridad y retención | **Máscara implementada y probada en Rust.** Seis bits RE-17 v1, con `unsigned_build` referido al manifiesto oficial. Los 90 días, lectura como desconocido tras vencimiento, purga y backups requieren integración. Queda el vector independiente `integrity.json` y PD-8/PD-9. |
| H-07 Vincular instalación y cuenta | **Diseño C1.** Fusión atómica, conservación de historial, migración única y tratamiento de coincidencias por red. X8/C3 deben ejecutar CT-VN. Q24/PD-4 sigue pendiente. |
| H-08 Aceptar y borrar instalación | **Diseño C1.** Documentos vigentes por alta, aceptación de edad, lápida, recibo firmado y constancia posterior. X1 debe ejecutar CT-AC con almacenamiento transaccional. |
| H-09 Uniformidad del login | **Diseño C1.** Solo el límite de red devuelve 429, con respuesta uniforme ante cuenta inexistente, bloqueada o limitada por cuenta. CT-LG y ADM-05 requieren el servicio ensamblado y persistencia tras reinicio. |
| H-10 Portabilidad y medios | **Pendiente X6.** Hay guía de distribución sin firma. Siguen pendientes correcciones nativas, almacén seguro, navegador/loopback, prueba IOP-1 y MP4 de ocho escenas con medios reales en Windows y Linux. |
| H-11 Restauración e infraestructura | **Diseño C1/X3.** Replica set de un miembro o Atlas con transacciones, `/readyz`, journal externo y modo restauración. Falta infraestructura Cloud y ensayo CT-RS con RPO/RTO medidos. |
| H-12 Firma oficial y cobro | **Superado por DD-14.** Quedan verificación de artefactos y guía por plataforma. El cobro vive en web y su habilitación depende de cuenta/dominio, política y CT de pagos. |
| H-13 Autorización MCP | **Diseño C1/C4a/C5.** Identidad por objeto y aprobación ligada a principal, acción y parámetros. Falta integrar cada herramienta y ejecutar CT-MCP. El bearer MCP de loopback sigue siendo transporte local. |
| H-14 Aceptación, importe y renovación | **Diseño C1.** Oferta e intento ligados, privacidad informativa, confirmación conservable y aviso por ciclo. Quedan PD-10/PD-11, revisión jurídica, adaptación a capacidades de cada proveedor y CT-CO. |
| H-15 Reembolsos y cierre | **Diseño C1.** Rutas diferenciadas, prioridad de menores y cancelación en el cierre. La renovación anual olvidada queda deshabilitada provisionalmente en PD-12. Faltan validación jurídica y CT-RF/CT-PP. |
| H-16 Elegibilidad y economía | **Actualizado por DD-14/DD-16.** El cobro base ya no incorpora firma oficial. El puerto común admite Stripe y PayPal. Stripe, PayPal estándar y micropagos requieren evidencia de sus respectivas cuentas y tarifas antes de publicar importes. PD-13/PD-14 y CT-PV/CT-PP siguen abiertos. |
| H-17 Integración de endpoints | **Asignación provisional.** CA-3 B registra X1/X8/X2/C6 en OpenAPI y el recorrido CT-IN. Debe resolverse la discrepancia entre implementación Rust local y handoff Node antes de elegir el ensamblaje. |
| H-18 Créditos web | **Dominio puro parcial y diseño.** Semicréditos 2/3/4, tope 80, con la concurrencia tratada aparte. Quedan validación de periodos/reposiciones, despliegue y mediciones en Fase W. |
| H-19 Reglas UTC | **Rust puro y diseño.** El tiempo entra como UTC y el contrato asigna Q-01..Q-12. Los límites compartidos y la fecha de reposición necesitan CT-UT y el servicio integrado. |
| H-20 Índice y vigencia | **Actualización documental.** Firma previa al cobro queda como historial. El mismo ID en C1 se usa para PayPal y hace ambigua la trazabilidad. Conviene asignar allí un identificador propio de DD-16 o agregar espacio de nombres al índice. |
| H-21 Línea base | **Actualizada.** `main` ya tiene C1 provisional, código y vectores de `ferimenty-licensing`. Cloud ejecutable y web no están integrados en `main`. Los avances de ambas ramas de trabajo se detallan abajo. |

### X1–X6 y orden de integración

| Trabajo | Estado y siguiente verificación |
| --- | --- |
| **X1** Cuentas y sesión web | Handoff pide IOP-1 y propone servicio Node. La rama `slice/cloud-core` guarda en `99bd48f` los casos de uso y puertos Rust y el manifiesto de `ferimenty-cloud-testkit`. `cargo metadata` falla porque ese manifiesto carece de target. También faltan los módulos declarados `subscriptions`, `tickets` y `waitlist`. Falta acordar el runtime y demostrar IOP-1 con los seis archivos de vectores, además de tests de contratos/Mongo CT-LG, CT-AC y CT-VN. |
| **X2** Stripe y PayPal | X2a/X2b comparten el puerto y el trabajador de eventos. El diseño deja preparar adaptadores falsos y dev sin live. Ensayar primero recibo de eventos, estado convergente y derechos, luego modo prueba Stripe y sandbox PayPal. Las puertas de producción dependen de A0/X7/W3, cuentas de proveedor y política revisada. |
| **X3** Despliegue | C1 fija transacciones y restauración. La investigación de hosting sirve para elegir infraestructura. Están pendientes Mongo transaccional, secretos dev, TLS, journal, backups y restauración medidos. [23](23-hosting-barato-y-gratis.md) |
| **X4** Legal y textos | 18 ahora asigna a X4 los borradores y textos. W3/X7/X8 integran pantallas, sitio y enlaces. Correo, pagos, privacidad por proveedor, renovación y reembolsos requieren armonización y revisión antes de publicarse. |
| **X5** Revisión | Este seguimiento conserva el X5 inicial y documenta el estado de C1/DD-16. Restan las discrepancias señaladas abajo y la aceptación del servicio por C7. |
| **X6** Portabilidad | Puede avanzar con el inventario, la matriz y la distribución sin firma. C5 habilita la integración de secretos locales y enlace. La salida requiere Windows y Linux nativos con pruebas en perfil `media`, además del smoke MCP y la guía comprobada. |

Las ramas `slice/cloud-core` (`99bd48f`) y `slice/sitio-web` (`098bdc0`) conservan avances sobre la base `4718603`. La prueba de la rama web en una copia de `git archive` con Node 26.13.0 generó 34 archivos y pasó 1.049 comprobaciones de enlaces y 225 del contrato anterior con el mock. El chequeo CSP falló en 5 de 209 comprobaciones por enlaces canónicos al dominio de ejemplo. `slice/docker` permanece en `dbfe5e4` con evidencia histórica parcial y queda fuera de `main`. Reconciliar ambas ramas con los esquemas y rutas de DD-16 antes de integrarlas. X8 gestiona vínculo y C6 queda como dueño provisional de licencias, tickets, referidos y revocación. C5 integra el cliente y C7 ejecuta aceptación. [Handoff, §6–8](contratos/HANDOFF-CODEX-CLOUD.md#6-tareas-de-codex-x1-x2a-x2b-x3-x6-x7-x8-w1-w3)

### Discrepancias que deben resolverse antes de integrar

1. **Runtime e interoperabilidad.** El handoff anuncia Node para X1/C6 y un verificador Node independiente en `services/cloud/test/interop.test.mjs`. El plan y el árbol de trabajo traen puertos y casos de uso Rust, y X2b menciona `reqwest`. Fijar dónde vive el servicio y quién compone los adaptadores. Mantener el verificador independiente y el criterio de cobertura completa de IOP-1 aun si el servicio es Rust. En los árboles inspeccionados no aparece esa prueba Node. El crate prueba las posiciones de RE-17, pero falta el vector transportable `integrity.json` y el vector de destino HTTP real de FPP1. [Handoff, §5–6](contratos/HANDOFF-CODEX-CLOUD.md#5-prueba-de-interoperabilidad-que-codex-debe-construir-iop-1) · [Pendientes, P-1/P-2](contratos/CLOUD-C1-PENDIENTES.md#pendientes-para-un-slice-posterior)
2. **Propuestas PayPal.** DD-16 aprueba la integración. PD-13 y PD-14 dejan pendientes la equivalencia de cupón y el cambio con sucesora. La tabla de abiertas del handoff acaba en PD-12 aunque §3 remite a PD-13/PD-14. C1 §7 también acaba en PD-12. El ajuste posterior de 18 §12.2 ya separa X2a y X2b y distingue el ahorro de micropagos de los requisitos del servicio. Completar las referencias de C1 y del handoff. [18 §12](18-plan-suscripcion-referidos-y-proteccion.md#12-reparto-y-orden) · [C1 §7–8](contratos/CLOUD-C1.md#7-orden-de-congelación) · [Handoff, §2–3](contratos/HANDOFF-CODEX-CLOUD.md#2-qué-queda-abierto-decide-el-dueño-nada-de-esto-está-decidido)
3. **Recuperación y API del dinero.** La máquina PayPal basa la factura pagada en `PAYMENT.SALE.COMPLETED`, mientras el contrato propone reembolso vía `captures/{id}/refund`. Verificar en sandbox qué identificador y operación admiten los cargos recurrentes de esa cuenta antes de aplicar la ruta automática. Fijar un modo duradero de reanudar o desistir de la sucesora si la primera cancelación ya fue confirmada y falló el alta o nunca llegó la aprobación. Se necesita un caso CT que confirme que no se pierde la renovación por accidente y que el saldo ya pagado se conserva. [Máquina de PayPal](contratos/cloud-state-machines.md#7-paypal-subscriptions-mapeo-al-estado-de-dominio) · [Aceptación PayPal](contratos/CLOUD-PRUEBAS-ACEPTACION.md)

### Verificación del seguimiento

Perfil local macOS arm64. `ferimenty-licensing` pasó **25 pruebas Rust**, incluidas propiedades, leases promocionales y vectores. Mongo validó 29 colecciones, 36 ejemplos válidos y 137 inválidos sin fallos. OpenAPI validó 61 operaciones con tres avisos de estilo por redirecciones 303 que carecen de respuesta 2xx, dos de ellas de PayPal. El comprobador de enlaces ahora reconoce los casos con sufijo `(S)` de sandbox e incluye las instrucciones del sitio PayPal. Pasó con 17 archivos, 14 PD y 132 CT. Las pruebas de servicio, proveedor y navegador quedan fuera de estos resultados. La lectura del árbol y `cargo metadata --no-deps --locked --format-version 1` en la rama Cloud confirmaron el bloqueo de compilación de su workspace. Para reproducir la evidencia web del otro slice, consultar `git show 098bdc0:web/README.md`.

```sh
PATH="/opt/homebrew/opt/rustup/bin:$PATH" CARGO_TARGET_DIR="$HOME/.cargo-target-ferimenty" CARGO_BUILD_JOBS=2 cargo test --locked -p ferimenty-licensing
python3 -I docs/contratos/cloud-mongo-schemas/check_schemas.py
npx --offline --yes @redocly/cli@1.34.0 lint docs/contratos/cloud-api.openapi.yaml
python3 -I scripts/check-doc-links.py
git diff --check
```

## Revisión original · 2026-11-20

Fecha de revisión: 2026-11-20. Alcance X5 de [18 §Instrucciones para Codex](18-plan-suscripcion-referidos-y-proteccion.md#instrucciones-para-codex) y [18 §12](18-plan-suscripcion-referidos-y-proteccion.md#12-reparto-y-orden). Revisión documental y estática del árbol local. La severidad indica el impacto de implementar el diseño como está escrito. Esta revisión deja propuestas para los responsables del diseño y de su implementación.

> **Actualización del 2026-11-20 (DD-14): no habrá firma de código.** El dueño no contrata Apple Developer ni certificados de Windows; la distribución sin firma es permanente por ahora y el cobro no depende de la firma. **DD-14 deroga DD-9.** Los hallazgos **H-12** y **H-20** y las filas de CA-7, DD-7, DD-9, X2, X3 y X6 que condicionan el cobro a la firma quedan **superados**; se conservan como historial de la revisión. Plan vigente: [18 DD-14](18-plan-suscripcion-referidos-y-proteccion.md#decisiones-del-dueño-2026-11-19) y [guía de instalación](guia-instalacion-sin-firma.md).

## Crítico

### H-01 · La confirmación del webhook puede perder revocaciones y reembolsos

- **Evidencia.** El diseño inserta el ID del evento antes de procesar, responde 200 sin acción ante cualquier reentrega y permite el procesamiento asíncrono. La reconciliación nocturna solo consulta suscripciones activas. Si el proceso cae justo después de insertar el ID, una reentrega no aplicará el evento. Hooks de reembolsos, disputas y bajas tienen efectos propios que el estado actual de la suscripción no reconstruye por sí solo. [18 §5.4, §10.4–10.6 y §10.9](18-plan-suscripcion-referidos-y-proteccion.md#104-webhook-de-stripe) · [Stripe, entrega y duplicados](https://docs.stripe.com/webhooks)
- **Riesgo.** Cobro, reembolso y derechos locales podrían divergir de manera persistente. Un equipo conectado podría recibir otro lease después de un reembolso o contracargo que debió impedir su renovación.
- **Cambiar · DD-2, DD-11, C1/X2.** Persistir el evento autenticado como trabajo reanudable antes de responder 2xx. Distinguir pendiente, en proceso recuperable, aplicado y fallido con alerta. Aplicar derechos, estado de evento y efectos internos en una sola transición durable. Distinguir entrega y efecto económico, ya que eventos distintos pueden describir la misma ocurrencia. Usar identificadores idempotentes para efectos externos y reservar un solo intento de Checkout pagable por cuenta antes de iniciar el pago, incluso con dos proveedores. Reconciliar suscripciones, reembolsos y disputas relevantes, con estados terminales. Criterio de salida en modo de prueba: caída tras guardar el evento y antes de aplicarlo, reentrega fuera de orden y pérdida de respuesta tras aplicar producen un solo efecto y convergen al estado correcto.

### H-02 · El estado de la suscripción y el derecho de acceso son distintos

- **Evidencia.** §10.6 concede Premium con `active`. Stripe permite ese estado en una suscripción con facturas enviadas incluso antes de pagar. `charge.refunded` incluye reembolsos parciales. §10.9 cancela la suscripción y revoca todos los dispositivos por reembolso, disputa o suspensión, mientras el borrador permite restablecer el acceso si una disputa confirma el cobro. [18 §10.6 y §10.9](18-plan-suscripcion-referidos-y-proteccion.md#106-estados-de-la-suscripción-y-efecto-en-los-derechos) · [Borrador §9](legal/politica-de-reembolsos-y-bajas.md) · [Stripe, API de suscripciones](https://docs.stripe.com/api/subscriptions/update) · [Stripe, eventos de reembolso](https://docs.stripe.com/refunds#refund-events)
- **Riesgo.** Se podría emitir un lease antes de confirmar el pago, cancelar por un reembolso parcial, borrar fuentes promocionales independientes o duplicar un reintegro durante una disputa.
- **Cambiar · DD-2/DD-4/DD-11, S14/S15, C1/X2.** Separar contrato de suscripción, factura pagada y periodo, reembolso por cargo con importe/moneda/estado, disputa y suspensión. Revocar la fuente afectada por una devolución que extinga ese derecho. Preservar compensaciones parciales y fuentes independientes. Modelar reembolso pendiente/fallido, disputa abierta/cerrada y su precedencia sobre la renovación. C1 debe fijar cómo se restablece el acceso y qué ocurre si el pago o el reembolso se refiere a un periodo histórico. Probar pago pendiente, devolución parcial, refund fallido y disputa resuelta en ambos sentidos antes de abrir cobros.

## Alto

### H-03 · Dos vencimientos y un solo consumo por ticket

- **Evidencia.** El ciclo define vencimientos antes y después de activar, pero `FTK1` solo firma `exp` y el control LIC-04 pide rechazar la segunda activación. Falta distinguir otro intento de uso de un reintento de la misma operación tras una respuesta perdida. [18 §7.4 y §9.4](18-plan-suscripcion-referidos-y-proteccion.md#74-ciclo-del-ticket) · [19 LIC-04](19-antiingenieria-inversa-y-mcp.md#62-controles)
- **Riesgo.** Una caída transitoria podría consumir la cuota y dejar al usuario sin llave o sin cierre. Una fecha ambigua puede cortar un trabajo largo o volver a conceder una operación que ya terminó.
- **Aceptar con ajuste · CA-1, CA-4, Q19, C1/C2/C5.** Proponer CA-1 A provisionalmente, un ticket por proyecto al primer paso que carga P1, y 15 min desde emisión para activarlo y 12 h desde la primera activación para cerrarlo. Firmar el plazo de activación en `FTK1` y el de cierre en la respuesta de activación. Explicitar qué pasos consumen cuota, qué significa volver a usar el proyecto con un ticket vigente y qué exportaciones de resultados existentes quedan disponibles. Reintentar la misma operación autenticada devuelve su resultado autorizado sin otra transición ni descuento. Otra operación sobre un ticket ya activado se rechaza. Probar carrera activar/expirar, caída tras confirmar una activación y reintentos de cierre posteriores al cierre.

### H-04 · El ledger, la reserva y los bonos requieren un mismo compromiso

- **Evidencia.** El contador individual se actualiza con `$inc` sin transacción y el ledger se declara autoritativo. Una emisión también crea un ticket y una reserva y puede consumir un bono. La caducidad sin activación devuelve la unidad. Los nombres `usuario_id`, `sujeto_id` y sus índices difieren entre colecciones. [18 §5.4, §7.1, §7.4 y §9.6](18-plan-suscripcion-referidos-y-proteccion.md#54-modelo-de-datos-de-cloud-alcance-de-c1-detalle-en-el-contrato)
- **Riesgo.** Concurrencia, fallo parcial o reintento pueden descontar dos veces, dejar cupo retenido, devolver a otro día o contar un bono ya caduco.
- **Cambiar · DD-1, DD-3, DD-4, CA-1, CA-4, S3, C1/C2/C3.** Una transacción condicional debe fijar emisión, reserva, saldo y ledger con el sujeto tipado, operación idempotente y versión del derecho. Un mecanismo equivalente necesita una recuperación verificable. El asiento debe identificar fuente, periodo y cantidad original. Un cierre fija un solo resultado terminal. La expiración sin activar o anulación verificable repone como máximo una vez en la fuente y periodo originales. Haber cruzado las 00:00 UTC o vencido el bono jamás transfiere saldo al periodo actual. La expiración tras activar consume la reserva. Mantener máximo un ticket de video en el estado activo por dispositivo. Un TTL de purga se aplica después de resolver las transiciones de negocio. Probar carreras sobre la última plaza y el último bono, reintento tras commit, anulación junto con expiración y liberación de una reserva emitida antes de medianoche UTC. [MongoDB, transacciones](https://www.mongodb.com/docs/manual/core/transactions/)

### H-05 · El lease necesita claims y vigencias propias

- **Evidencia.** `FRL1` lleva `bundle_min`; el lease autoriza bundles hasta un `bundle_max` que no figura en `FRL1`. §9.3 y §9.5 generalizan que solo un ticket habilita activos, aunque §9.7bis habilita P1 offline por lease. `premium_hasta` agrega suscripción, gracia de mora y recompensas, mientras el lease suma tres días a ese valor. [18 §7.1, §9.3–9.7bis y §10.6](18-plan-suscripcion-referidos-y-proteccion.md#97bis-lease-premium-y-generación-sin-conexión-dd-2) · [19 §6 y LIC-17](19-antiingenieria-inversa-y-mcp.md#6-licencias-y-derechos-en-el-cliente-lic-xx)
- **Riesgo.** Un cliente puede aplicar un rango de versiones distinto al del servidor, sumar dos veces la gracia o alargar un pase de un día. Un rechazo explícito tras reconectar debe retirar localmente la autorización, incluso si la fecha firmada sigue vigente.
- **Cambiar · DD-2, CA-2, S15/S29/S34, C1/C4b/C5.** Especificar las dos autorizaciones en C1: ticket en línea y lease firmado, vigente y ligado al dispositivo sin conexión. Vincular al lease el alcance, la llave envuelta, el rango de bundles, las fechas y la versión de revocación. Definir una serialización firmada y vectores para las dos claves del dispositivo, y ligar cada prueba de posesión al método, destino, cuerpo, identificador de operación y vigencia. Derivar un vencimiento de la fuente autorizada, con una sola gracia y tope de 35 días. Probar vencimiento nominal, mora, refuerzo a siete días, banner al menor de los dos vencimientos, reinicio sin red y primera reconexión tras revocar. Definir por separado el alcance offline de pases y días promocionales.

### H-06 · La telemetría DD-10 requiere retención ejecutable y significado estable

- **Evidencia.** La máscara se incluye en filas cuya retención es la cuenta o 13 meses, aunque §10.8 propone 90 días para la máscara. `dispositivos.banderas` e `instalaciones.banderas_integridad` tienen nombres distintos. RE-17 reserva `unsigned_build` para un build fuera del manifiesto en la etapa gratis. 18 debe adoptar esa definición al derivar `integridad_ok` de «máscara cero y build oficial». El contrato de usuario decía «resultado binario» pendiente de aprobación. Los dos borradores afectados se ajustaron durante esta revisión. [18 DD-9/DD-10, §5.4, §9.11 y §10.8](18-plan-suscripcion-referidos-y-proteccion.md#108-datos-mínimos-que-se-usarían-dd-8) · [19 RE-17 y RE-44](19-antiingenieria-inversa-y-mcp.md#72-firma-notarización-y-entorno-de-ejecución) · [Contrato de usuario §2.7](legal/contrato-de-usuario-licencia-de-uso.md#2-licencia-que-te-damos-sobre-el-servicio)
- **Riesgo.** Retención superior a la aprobada, builds legítimos marcados como manipulados o decisiones de suspensión basadas en datos expirados o ausentes.
- **Cambiar · DD-5, DD-8/DD-10, CA-5 cerrada, Q23 cerrada, C1/C4b/X4.** Contratar nombre, versión y posiciones de bits fijos. Registrar hora de observación, purga por campo o colección efímera y tratamiento de copias. Representar ausencia y caducidad. Aplicar el vencimiento en lectura aunque la purga física del TTL sea posterior. Verificar el manifiesto oficial durante la distribución gratis y marcar la falta de firma como fallo cuando la política del build exige firma (con DD-14 ninguna política exige firma oficial: `unsigned_build` significa «build no oficial», RE-17). Distinguir afirmación de cliente y evidencia del servidor. El contrato de usuario y la política de privacidad ahora describen la máscara, sus límites y su retención provisional. [MongoDB, índices TTL](https://www.mongodb.com/docs/manual/core/index-ttl/)

### H-07 · Vincular una instalación a una cuenta puede duplicar usos y canjes

- **Evidencia.** DD-4 admite un canje por tipo por sujeto. §7.5 migra recompensas pendientes a una cuenta, pero no define qué sucede con los canjes consumidos, contadores del día ni derechos anónimos activos. `codigos_referido` se describe como uno por cuenta en §5.4 y como perteneciente también a una instalación en §8.7. El invitado necesita un ticket completado para aportar al referente, aun cuando el lease offline registra recibos sin tickets. [18 §5.4, §7.5 y §8.2–8.7](18-plan-suscripcion-referidos-y-proteccion.md#87-referidos-con-instalaciones-anónimas-dd-1-dd-4)
- **Riesgo.** Una vinculación concurrente puede emitir derechos duplicados, volver elegible un canje consumido o contabilizar el mismo invitado dos veces. Los hogares o redes compartidas pueden quedar excluidos si una coincidencia de hash se trata como prueba de abuso.
- **Cambiar · DD-1/DD-3/DD-4, S5–S9/S18/S37, Q24, C1/C2/C3.** Definir el enlace atómico con posesión de la instalación y sesión válida, el destino por tipo de beneficio y la política de historial de canjes, contadores y tickets abiertos. Fijar índices tipados para código, dueño e invitado, con reglas de colisión y cancelación. Reservar el criterio actual de aportación al ciclo de referidos para un ticket de video completado en servidor, hasta autorizar otra evidencia. Explicitar cómo el sistema comunica el efecto de un hash compartido. La huella de pago sigue pendiente de Q24.

### H-08 · La aceptación y eliminación de instalaciones aún no cierran el contrato

- **Evidencia.** En §7.5 una petición envía una aceptación y crea instalación y constancia. En 05 hay varias filas por documento con una acción de cierre, conservadas tras la eliminación. 18 prevé permitir pedir la constancia mediante petición firmada, aunque la fila de instalación con la referencia de clave se borra. El mismo endpoint de alta devuelve la licencia con la misma clave, sin precisar la respuesta si la instalación ya se borró o la aceptación cambió. [18 §7.5 y §10.8](18-plan-suscripcion-referidos-y-proteccion.md#75-derecho-anónimo-por-instalación-dd-1) · [05 §3.20–3.21](05-modelo-datos-mongodb.md#321-aceptaciones-evidencia-append-only)
- **Riesgo.** Una reinstalación o reentrega puede revivir identidad borrada, contar mal el límite o crear una licencia sin aceptación válida. Al borrar la clave verificable, el sistema pierde la forma de autenticar el acceso a la prueba retenida.
- **Cambiar · DD-1/DD-5/DD-8, S26/S33/S35, C1/X1/X4.** Definir catálogo vigente de primera instalación y registros por documento inmutables en la misma transacción que el alta, con declaración de mayoría de edad separada y sin IP en el comprobante. Diseñar un recibo firmado al borrar y el mecanismo mínimo de prueba posterior, sujeto a la política de retención. Separar alta idempotente y renovación. Probar caída tras alta, reintentos del mismo ID, clave pública discordante, borrado con un ticket abierto y solicitud posterior de constancia. Tratar cinco altas como límite de altas nuevas de ese hash y día UTC. Instalaciones anteriores, bonos y cambios de red quedan fuera de la cifra ilustrativa de 20 videos.

### H-09 · X1 debe definir qué respuestas son uniformes y para quién

- **Evidencia.** AUT-06/07 exige cuerpo, estado y tiempos equivalentes para cuenta existente, inexistente y bloqueada. 18 propone `429` con `Retry-After` para el bloqueo de IP y backoff por cuenta. X1 prueba ambos comportamientos sin especificar precedencia. 06 ADM-05 añade un factor extra al administrador, pero §12.2 no lo incluye entre los controles de aceptación de X1. [18 §10.1–10.3 y §12.2](18-plan-suscripcion-referidos-y-proteccion.md#102-límites-backoff-bloqueo-y-captcha-valores-iniciales-calibrables) · [06 AUT-06/07/09 y ADM-05](06-plan-de-seguridad.md#41-autenticación-y-cuentas-aut)
- **Riesgo.** Diferencias en estado, cabeceras, tiempos o desafíos pueden revelar existencia, bloqueo o rol de una cuenta. Tras un reinicio los límites en memoria podrían dejar de aplicarse.
- **Cambiar · DD-1/DD-5, Q10, X1/C1.** Mantener la respuesta uniforme para límites por cuenta y par cuenta/red. Reservar `429` y `Retry-After` para límites generales de red que solo dependan del tráfico de esa red. Incluir ADM-05 y la revocación de sesiones, pruebas de igualdad de forma, estados, cabeceras y latencias, y prueba de reinicio para los límites que deban perdurar. Documentar privacidad y cabeceras confiables del proxy junto con la retención DD-5. Mantener el alta anónima como contrato distinto que autentica posesión y evita requerir una cuenta. Describir el correo como desafío de acceso sin atribuirle garantía AAL2 y exigir el factor independiente previsto para el administrador. [NIST SP 800-63B-4, autenticación fuera de banda](https://pages.nist.gov/800-63-4/sp800-63b.html#out-of-band-devices)

### H-10 · La salida X6 requiere correcciones nativas y medios reales

- **Evidencia.** Chromium invoca `.process_group(0)` y el cierre de grupos de procesos con supuestos Unix. La búsqueda de FFmpeg/FFprobe separa `PATH` con `:`. El criterio X6(b) cita el perfil `fake` aunque sustituye la captura y el ensamblado. [Captura](../crates/ferimenty-adapter-capture-chromium/src/lib.rs#L365) · [Medios](../crates/ferimenty-adapter-ffmpeg/src/lib.rs#L61) · [18 §12.2, X6](18-plan-suscripcion-referidos-y-proteccion.md#122-tabla)
- **Riesgo.** Una validación en Mac o de un MP4 simulado puede aprobar un release que no compila en Windows o no produce medios reales. Un fallo de cierre también puede dejar procesos del navegador vivos.
- **Cambiar · DD-7/DD-9, Q22, X6.** Probar de forma nativa compilación, captura y cierre de procesos, FFmpeg/FFprobe con libass, TTS por plataforma, stdio e instalación limpia. Usar `media` para la salida de ocho escenas con captura y ffmpeg reales. Los criterios y comandos propuestos se detallan en el inventario X6.

### H-11 · El empaquetado Docker privado y un backup aislado no completan X3

- **Evidencia.** La rama `slice/docker` documenta Compose y un build Linux arm64 privado con eSpeak NG. El checkout de `main` no tiene `deploy/cloud/` ni un contrato C1. 18 contempla un host pequeño y transacciones de varios documentos, y el núcleo actual exige loopback. La restauración que pide X3 debe coordinarse con la conservación de bajas y revocaciones. [Distribución](distribucion.md#docker-y-vps) · [18 §5.1, §5.4 y §12.2](18-plan-suscripcion-referidos-y-proteccion.md#51-decisión-d) · [05 §11](05-modelo-datos-mongodb.md#L1229)
- **Riesgo.** Mongo standalone no respalda el contrato transaccional y un único host no asegura alta disponibilidad. Una restauración antigua puede reactivar cuentas, licencias o recompensas revocadas, y los resultados del Docker privado no acreditan autenticación pública ni la capacidad del VPS.
- **Cambiar · DD-6, Q12, X3/C1.** Acordar Mongo con replica set de un miembro durante la etapa de un solo host, o una alternativa que cumpla las mismas invariantes. Probar restauración aislada, reaplicar lápidas y revocaciones posteriores al backup y reconciliar pagos y ledger antes de reabrir. Mantener el Docker privado como evidencia de empaquetado parcial. Los dos entornos necesitan criterios de salida propios. [MongoDB, transacciones](https://www.mongodb.com/docs/manual/core/transactions/)

### H-12 · Los criterios históricos de firma pueden abrir el cobro antes de DD-9

> **SUPERADO por DD-14 (2026-11-20).** Ya no hay firma oficial que verificar antes del cobro: el cobro no depende de la firma (DD-13) y DD-9 está derogada. El riesgo de fondo (un checklist de la etapa gratuita que se lea como autorización de Checkout real) se resuelve de otro modo: el cobro lo gobierna Q1/X2, no la firma, y el checklist de §14 de 18 sigue exigiendo SHA-256 y minisign (RE-40..RE-45, permanentes). Texto original conservado abajo.

- **Evidencia.** §14 de 18 admite la salida con SHA-256 y minisign, S30 remite al criterio de §7.4 de 19, y el texto histórico de 19 conserva 10/25 pagantes. DD-9 cierra la decisión y exige pasar por firma oficial antes del primer cobro. [18 DD-9 y §14–15](18-plan-suscripcion-referidos-y-proteccion.md#14-checklist-de-verificación) · [19 §7.4](19-antiingenieria-inversa-y-mcp.md#74-distribución-sin-firma-oficial-permanente-por-ahora-dd-7-dd-9-dd-13-dd-14)
- **Riesgo.** Un checklist aprobado en la etapa gratuita puede interpretarse como autorización para activar Checkout real.
- **Cambiar · DD-7/DD-9, CA-7 cerrada, S30, X2/X3/X6/C4b.** Registrar dos entregas con evidencias distintas: artefacto gratis con canal oficial, SHA-256 y minisign, y apertura del cobro tras verificar firma/notarización en macOS y la ruta Store/MSIX u OV en Windows según el alcance autorizado. Mantener las credenciales de prueba separadas de producción.

### H-13 · Configurar stdio y etiquetar respuestas MCP no sustituyen la autorización

- **Evidencia.** MCP-09 prevé confirmación por un canal fuera del cliente y MCP-25 describe scopes de lanzamiento en stdio. La implementación actual autentica el transporte HTTP local con un solo bearer y no presenta una identidad Cloud. La fidelidad de `structuredContent` al esquema de herramientas no autoriza datos ni órdenes. [19 §5.2–5.3](19-antiingenieria-inversa-y-mcp.md#52-tabla-de-controles) · [Transporte MCP](../crates/ferimenty-adapter-mcp/src/transport.rs)
- **Riesgo.** Una herramienta destructiva podría aceptar una aprobación asociada a otra acción o identidad, o procesarla dos veces bajo concurrencia. Un texto proporcionado por el modelo puede parecer una aprobación.
- **Cambiar · Q16, C1/C4a/C5.** El ámbito de inicio de stdio acota la sesión. Cada acción sensible además valida identidad y alcance sobre el objeto. Las aprobaciones deben salir de la UI de confianza, ligar principal, acción, ámbito, hash de argumentos y vencimiento, y consumirse atómicamente antes del efecto. Sin canal de aprobación disponible, la acción se rechaza. Tratar contenido estructurado como dato no confiable, incluso si valida contra el esquema. Probar que solicitudes concurrentes solo confirman una vez y que cambiar argumentos o principal invalida la prueba.

### H-14 · Falta unir el consentimiento, el importe final y el aviso de renovación

- **Evidencia.** §10.9 dice «siete casillas», aunque privacidad es informativa y ejecución inmediata es condicional en 18 y figura como exigida en 05. El ejemplo de 05 aún usa `usuario_id` y los ejemplos de 22 usan divisa y fechas fijas. El registro guarda salida del aviso, mientras el borrador promete aviso en app y remedio ante omisión. La guía de Stripe indica que el intervalo de recordatorio es configurable. [18 §10.9](18-plan-suscripcion-referidos-y-proteccion.md#109-reembolsos-avisos-de-renovación-bajas-y-aceptación-al-suscribirse-dd-8-doc-22) · [05 §3.20–3.21](05-modelo-datos-mongodb.md#321-aceptaciones-evidencia-append-only) · [22 §8](22-politica-reembolsos-y-piratería-análisis.md) · [Stripe, recordatorios](https://docs.stripe.com/billing/revenue-recovery/customer-emails#renewal-reminders)
- **Riesgo.** La aceptación podría acreditar una oferta diferente de la cobrada, y un aviso ausente o rebotado podría dejar a Ferimenty sin evidencia ni procedimiento.
- **Cambiar · DD-11, Q1/Q26, C1/X2/X4.** Separar aceptación y aviso informativo. Usar textos ES/EN parametrizados por oferta y el precio final, mantener fecha efectiva, renovación, impuestos, cupones y descriptor, y ligar el registro de C1 con el intento específico de Checkout. Entregar confirmación conservable. Programar el aviso por ciclo con monto, moneda, versión, entrega/rebote y fecha real. Revisar con abogado cómo cumplir el aviso de al menos cinco días naturales en México y el de 15–45 días en California para contratos iniciales de al menos un año. ROSCA exige divulgar términos antes de pedir datos de cobro, consentimiento expreso y cancelación simple. [LFPC, art. 76 Bis VIII–IX](https://www.diputados.gob.mx/LeyesBiblio/pdf/LFPC.pdf) · [Fiscalía de California](https://www.oag.ca.gov/news/press-releases/attorney-general-bonta-issues-consumer-alert-california%E2%80%99s-automatic-renewal-law) · [15 USC §8403](https://uscode.house.gov/us/usc/119-124/t15/s8403/)

### H-15 · Las excepciones de reembolso necesitan rutas propias, incluso tras un cierre

- **Evidencia.** El borrador §5.7 y 22 §8 mencionan reembolso de renovación anual olvidada sin uso, mientras el flujo automático de 18 §10.9 comprueba primer cobro. Los procedimientos de 09 y 13 priorizan la protección de menores pero son anteriores a pagos y al sujeto instalación. El borrador y 18 dependen de huellas y cuentas que pueden haber desaparecido al borrar. [18 §10.9](18-plan-suscripcion-referidos-y-proteccion.md#109-reembolsos-avisos-de-renovación-bajas-y-aceptación-al-suscribirse-dd-8-doc-22) · [22 §7–8](22-politica-reembolsos-y-piratería-análisis.md) · [Borrador §5, §7 y §10](legal/politica-de-reembolsos-y-bajas.md) · [09](09-legal-menores-y-terminos.md) · [13](13-procedimientos-menores-y-denuncias.md)
- **Riesgo.** Copiar la promesa de una plantilla puede ampliar DD-11 sin una forma de comprobar uso offline. Un cierre podría dejar cobros activos, impedir devolver al pagador o equiparar la protección de un menor con una sanción.
- **Cambiar · DD-1/DD-2/DD-11, S14/S19/S41/S42, Q24, C1/X2/X4.** Documentar la excepción anual solo si se aprueba explícitamente. Añadir a la saga de menores y de cierre la suspensión de cobros futuros, la devolución al pagador por el medio original y la reconciliación tras borrar. Conservar solo los datos y plazos jurídicamente necesarios. Cubrir instalaciones sin correo, prioridad del procedimiento de menores, y remedios legales independientes de la oferta voluntaria y de sus llaves por cuenta, instalación o tarjeta. Validar la etiqueta comercial de siete días frente a LFPC arts. 56 y 77. Si se amplía fuera de México y EE. UU., corregir la referencia argentina derogada de 22 y revisar aplicabilidad del precedente de streaming europeo. [LFPC](https://www.diputados.gob.mx/LeyesBiblio/pdf/LFPC.pdf) · [Argentina, Disposición 954/2025](https://www.argentina.gob.ar/normativa/nacional/disposici%C3%B3n-954-2025-417152/texto) · [Argentina, Disposición 3/2026](https://www.argentina.gob.ar/normativa/nacional/disposici%C3%B3n-3-2026-423007/texto) · [TJUE C-234/25](https://curia.europa.eu/site/upload/docs/application/pdf/2026-07/cp260097en.pdf)

### H-16 · La alternativa de cobro exige una cuenta elegible y una economía recalculada

- **Evidencia.** 18 §6 y 21 §§1–3 tratan Managed Payments como alternativa, aunque la elegibilidad vigente no incluye sedes comerciales mexicanas. OXXO excluye el MCC 6538, no permite pagos recurrentes ni reembolso nativo. PayPal publica condiciones separadas para micropagos, conversión y disputas. Varias cifras domésticas del plan aplican tarifas MXN a precios de referencia USD, no a MXN 35/269. [18 §6](18-plan-suscripcion-referidos-y-proteccion.md#6-economía-unitaria) · [21](21-pagos-latam-usa-y-fiscal.md) · [Stripe, elegibilidad](https://docs.stripe.com/payments/managed-payments/eligibility) · [Stripe, OXXO](https://docs.stripe.com/payments/oxxo) · [Stripe, precios MX](https://stripe.com/mx/pricing?locale=es) · [PayPal, tarifas MX](https://www.paypal.com/mx/business/paypal-business-fees)
- **Riesgo.** El proveedor alternativo puede ser incompatible con la cuenta o el producto, y el equilibrio puede quedar por encima del umbral comunicado.
- **Cambiar · Q1/Q3/Q4/Q11, S1/S2/S20/S22/S24/S28/S38–S41, X2/X4.** Mantener Stripe México provisional y PayPal como interfaz. Solicitar y verificar elegibilidad para micropagos, recurrencia, reembolso y divisa antes de activarlo. Confirmar el MCC y las condiciones de reintegro antes de ofrecer OXXO. Recalcular con precios locales, IVA sobre comisiones, Stripe Tax donde aplique y mezcla de divisas y periodos explícitos. Separar margen operativo y flujo de caja, y modelar la comisión retenida cuando se reembolsa. Véase la sensibilidad de referencia más abajo.

## Medio

### H-17 · Falta el responsable de la integración real de endpoints en el orden de §12

- **Evidencia.** La opción B de CA-3 crea C6 en la tabla, pero el diagrama y las olas omiten ese paso y la dependencia de C5 solo nombra X1-login. El hito final dice licencia C1 y ticket C2, aunque C1 define el contrato y C2 el dominio puro. [18 CA-3 y §12.1–12.3](18-plan-suscripcion-referidos-y-proteccion.md#12-reparto-y-orden)
- **Riesgo.** Cliente, dominio y servicio pueden cumplir sus pruebas aisladas y quedar sin una composición de producción que alguien posea.
- **Aceptar y cambiar · CA-3, Q19, X1/C1/C6/C5.** Proponer B por la frontera entre autenticación y licencias. 27/27 es una estimación de esfuerzo. Bajo B, X1 posee la composición de Cloud, sesiones, alta anónima y registro de dispositivos; C6 implementa licencias, tickets, llaves y revocación en el mismo servicio. C1 define I/O y modelos; C2/C3 entregan las decisiones de dominio. Conectar `C1 + base X1 → C6 → C5 E2E`. Si se elige A, esa dependencia apunta al módulo de licencias de X1. Incluir en un arranque integrado el recorrido alta → licencia → ticket → activación → cierre, y comprobar por separado pago, reembolso y canje.

### H-18 · Los topes web y el presupuesto estiman unidades distintas

- **Evidencia.** La opción C convierte 6 videos/día en 180 créditos/mes, que supone 30 días a 1 crédito por video. §7.1 pesa `medium` 1.5 y `high` 2. En 30 días el máximo bajo esas ponderaciones sería 270 créditos para `medium` y 360 para `high`, aproximadamente USD 7.45 y USD 9.94 al costo por crédito del plan. En meses de 31 días serían 279 y 372 créditos. Diez usuarios activos a la vez no representan diez suscriptores durante el mes. Cincuenta personas podrían rotar y consumir 2,000 créditos Premium al mes, antes del uso gratis si se habilita. [18 §6.6–6.8 y §7.1](18-plan-suscripcion-referidos-y-proteccion.md#68-fase-w-web-con-ia-integrada-y-umbral-para-rentar-el-vps-dd-6)
- **Riesgo.** La opción C puede quedar por debajo del costo si admite todos los esfuerzos. La capacidad simultánea y la capacidad total mensual pueden dimensionarse mal, y la palabra «ilimitado» oculta un máximo que afecta la compra.
- **Aceptar y cambiar · CA-6, DD-6, Q20/Q21, S11/S12/S17/S36.** Mantener como propuesta de Fase W la opción A de §6.8: 20/40 créditos explícitos junto al precio y límites de esfuerzo y concurrencia visibles. Antes de decidir, corregir el peor caso de la opción C por esfuerzo y duración del mes, evaluar la cola de 10 activos por separado de la población mensual y medir costos/capacidad de los perfiles reales. Unificar las letras de opciones entre CA-6 y §6.8. W1 puede validar demanda sin decidir un plan ni rentar el VPS de IA.

### H-19 · Hay reglas residuales de zona local y límites de alcance contradictorios

- **Evidencia.** R8 usa UTC y §7.2 elimina el día de cuota local, pero §8.2 conserva «día de cuota local» para el pase y C2 pide día por zona y cambio de horario. Q-01 suma las generaciones local/MCP/web dentro del límite gratis y S11 indica 1 video web por día dentro de 4, pero el contrato de C2 enumera solo Q-01–Q-09, aunque existen Q-10 y Q-11. [18 DD-3, §7.1–7.2, §8.2, §8.6, §12.2 y S11](18-plan-suscripcion-referidos-y-proteccion.md#71-reglas-del-motor-de-cuotas-dominio-puro-tarea-c2)
- **Riesgo.** La interfaz y el motor pueden activar o vencer un pase en días distintos y reiniciar un límite en horas diferentes según el canal.
- **Cambiar · DD-3, S3/S7/S11, C1/C2/C3.** Usar UTC para cuotas, activación de pases y topes de referidos. Limitar la conversión a zona local a la presentación. Cuando la Fase W esté habilitada, el límite gratis web se prueba como subconjunto del total diario. Asignar formalmente Q-10 a X1 y Q-11 a C1/C4b/C5 y evitar que la numeración sugiera que todos los controles corresponden a C2.

## Bajo

### H-20 · El índice y las referencias de estado conservan decisiones antiguas

> **ACTUALIZADO por DD-14 (2026-11-20).** Las referencias a «firma previa al primer cobro», al criterio antiguo de firma (S30) y a CA-7/Q13/Q14/Q28 como pendientes quedan sustituidas: no habrá firma; S30 se reescribió y Q13, Q14 y Q28 están cerradas. El resto del hallazgo (QP-04, Q25) no cambia. Texto original conservado abajo.

- **Evidencia.** El índice documentaba CA-7 como pendiente en 19 y 21 pese a DD-9, y la lista de decisiones decía que Q25 aún esperaba aprobación. 19 QP-04 sigue indicando aprobación del dueño pendiente, mientras 18 la cierra bajo DD-11 como propuesta sujeta a abogado. S30 remite al criterio antiguo de firma sin mencionar DD-9. [Índice](README.md#estado-de-la-documentación) · [18 DD-9–DD-11 y §15](18-plan-suscripcion-referidos-y-proteccion.md#15-supuestos-numerados-confirmar-o-corregir) · [19 §11.3](19-antiingenieria-inversa-y-mcp.md#113-preguntas-y-decisiones-para-el-dueño)
- **Riesgo.** Un equipo puede reabrir preguntas cerradas o leer plazos históricos como requisitos de entrega vigentes.
- **Cambiar · DD-7/DD-9/DD-10/DD-11, CA-5/CA-7, Q23/Q25, S30.** El índice ya refleja firma previa al primer cobro, máscara RE-17 con límites y aprobación de reembolsos como propuesta. Actualizar después las referencias históricas de 18 y 19. El registro legal definitivo sigue sujeto a revisión.

## Informativo

### H-21 · Línea base del repositorio

- **Evidencia.** El MCP HTTP actual exige loopback y un token local. El router HTTP local indica que el futuro proxy deberá terminar TLS y autenticar, y la app ya tiene un gate para concurrencia de recursos locales. El playbook se incrusta mediante `include_dir!`. El manifiesto del workspace y la búsqueda estática no muestran un crate Cloud ni implementación de FRL1/FTK1. [MCP HTTP](../crates/ferimenty-adapter-mcp/src/transport.rs) · [HTTP local](../crates/ferimenty-adapter-http/src/lib.rs) · [Gate actual](../crates/ferimenty-app/src/gate.rs) · [Playbook](../crates/ferimenty-playbook/src/lib.rs) · [Workspace](../Cargo.toml)
- **Riesgo.** Una prueba de transporte local puede confundirse con autenticación de cuentas, autorización por ticket o validación de un despliegue público.
- **Aceptar · DD-1/DD-2/DD-6, C1/C4b/C5/X1.** Tomar el núcleo actual como línea base. La autorización por concesión debe cubrir entradas HTTP, CLI y MCP mediante los casos de uso que cargan P1. Inventariar dónde viven los activos P0/P1, y verificar luego el recorrido con contrato Cloud, sin promover el router local a servidor público sin los controles de X1.

## Resoluciones y decisiones vigentes

**[C1, contrato provisional]** Cada hallazgo tiene su resolución, endpoint, colección y casos de aceptación en [`contratos/CLOUD-C1.md`](contratos/CLOUD-C1.md) §6 (H-01..H-19). **H-12 queda superado por DD-14** (sin firma de código; ver CLOUD-C1 H-12). H-21 sin cambios: la línea base sigue válida y el crate `ferimenty-licensing` (C1b) ya existe en el repositorio.

| Referencia | Tratamiento en la revisión |
| --- | --- |
| CA-1 | Abierta. Propuesta provisional A, ticket antes de cargar P1. H-03 y H-04. |
| CA-2 | Cerrada por DD-2. Lease premium, gratis genera con conexión. H-05. |
| CA-3 | Abierta. Propuesta provisional B con C6 y dependencia de integración. H-17. |
| CA-4 | Abierta. Propuesta provisional 15 min para activar y 12 h desde activación para cerrar. H-03 y H-04. |
| CA-5 | Cerrada por DD-10. Máscara RE-17 con minimización y caducidad. H-06. |
| CA-6 | Diferida a Fase W. Opción A de §6.8 provisional y corrección de costes/precios visibles. H-18. |
| CA-7 | Cerrada por DD-9; **DD-9 derogada por DD-14 (2026-11-20): no habrá firma de código.** (Historial: distribución inicial sin firma mientras sea gratis y firma previa al primer cobro.) H-06, H-12 y H-20. |

| Decisión | Criterio aplicado |
| --- | --- |
| DD-1 | Alta gratis por instalación, cuenta para Premium pagado, riesgo de reinstalación aceptado. H-04, H-07, H-08 y H-09. |
| DD-2 | Generación premium offline con lease de hasta 35 días, aviso a cuatro días. H-01, H-02 y H-05. |
| DD-3 | Día UTC para cuotas, pases y topes. H-04, H-19. |
| DD-4 | Dos videos extra del invitado, un pase del referente gratis, premio P con tres días al invitado y cupón 30/40 para el referente pagado. Un canje por tipo, sin acumulación. H-04, H-07. |
| DD-5 | IP por HMAC rotativo y retención corta. H-06, H-08, H-09. |
| DD-6 | Un Cloud inicial. Lista de 50 y tope de 10 activos para el piloto de IA si se justifica. H-18 y H-11. |
| DD-7 | Riesgo de distribución sin firma oficial aceptado; **permanente por DD-14** (ya no con las condiciones de DD-9). Windows pendiente de prueba real. H-20, H-10 y H-12. |
| DD-8 | Minimización de datos, reembolsos y baja por piratería. Prevalecen DD-10 para integridad y DD-11 para la propuesta. H-06, H-08 y H-15. |
| DD-9 | **Derogada por DD-14 (2026-11-20).** (Historial: firma oficial antes del primer cobro, con minisign y SHA-256 en el periodo previo gratis.) H-06, H-12 y H-20. |
| DD-10 | Persiste la máscara de integridad dentro de límites enumerados. H-06. |
| DD-11 | Propuesta de política aceptada, pendiente de revisión legal. H-01, H-02, H-14, H-15 y H-20. |

## Orden de trabajo y criterios de desbloqueo

La regla previa a C1 de Instrucciones para Codex rige esta ejecución. Las filas «empieza ya» orientan qué preparar mientras se define el contrato. El diseño puede avanzar en papel y la implementación retoma cuando C1 exista y se validen las dependencias de la tarea. [18 §Instrucciones y §12](18-plan-suscripcion-referidos-y-proteccion.md#instrucciones-para-codex)

| Trabajo | Preparación con el árbol actual | Qué habilita implementación o integración |
| --- | --- | --- |
| **X1 Auth Cloud** | Especificar respuesta genérica, precedencia de límites, pruebas de sesiones y administración y frontera con C6. Inventariar modelos de 05 y controles de 06. | C1 fija identidad, esquema, OpenAPI, aceptación, enlace instalación/cuenta y prueba de posesión. CA-3 asigna licencias, llaves, ticket y revocación. W1 integra correo y cupo con los endpoints. |
| **X2 Stripe** | Revisar transiciones y criterios de reentrega, reembolsos y disputas. | C1 con pagos/derechos/aceptación y Q1 habilitan integración en modo prueba. (Superado por DD-14: la firma ya no condiciona la apertura de producción.) DD-11 requiere revisión legal de la propuesta antes de publicarla. |
| **X3 Infra y operaciones** | Planificar TLS, Mongo, secretos, backups, rotación, restauración y pruebas de retención. | C1 para contrato operativo de llaves, Q12 para custodia raíz y X1/X2 para alertas verificadas. (DD-14: no hay secretos de firma de plataforma; solo las claves minisign y de actualizaciones.) |
| **X4 Legal y pantallas** | Revisar borradores, preparar cambios de texto y criterios de aceptación. | C1/C2/C3 para pantallas e integración. Q1/Q26 para identidad y jurisdicción de textos, Q24 para huella de tarjeta y revisión del abogado para publicación. |
| **X5 Revisión** | Este informe y verificación documental. | Se replantea con la propuesta de C1, antes de congelar formatos y contratos. |
| **X6 Portabilidad** | Inventariar dependencias de macOS y diseñar la matriz de pruebas. | C1/C5 para almacén y licencias y resultados en plataformas reales para anunciar soporte. (DD-14: el artefacto es sin firma, permanente.) |

Para congelar C1, resolver CA-1/CA-4 y Q24, incorporar las pruebas de pagos, tickets, cuotas, privacidad e identidad descritas en los hallazgos críticos y altos y publicar formatos firmados, OpenAPI, esquemas e índices con casos válidos e inválidos. X1 y el responsable de licencias necesitan acordar su frontera antes de integrar. C1 no depende de decidir precios de Fase W.

## Sensibilidad económica de X2

Cálculo documental con valores del plan y tarifas primarias consultadas el 2026-11-20. Referencia de 18 MXN/USD e IVA de 16 % sobre comisiones. Para Stripe, `neto = P - (P × r + 3/18) × 1.16` en USD, donde `r` es 4.3 % para doméstico en MXN y 6.8 % para internacional cobrado en USD, incluido Billing y antes de Tax. [Stripe México](https://stripe.com/mx/pricing?locale=es) · [Stripe, IVA de sus tarifas](https://support.stripe.com/questions/taxes-on-stripe-fees-for-mexico-based-businesses?locale=es-419)

| Escenario | Neto o equilibrio estimado |
| --- | --- |
| MXN 35/269, doméstico | USD 1.6541/14.0057 |
| USD 1.99/14.99, internacional | USD 1.6397/13.6143 |
| 25 % MX, 75 % internacional, 70 % mensual y 30 % anual, menos USD 0.10/0.08 por pagante-mes | USD 1.3131 de aporte. Con costos fijos USD 15.45/25.03/55.03, **12/20/42** pagantes. |
| Mismo escenario con 0.5 % adicional de Tax sobre todo el volumen, solo como sensibilidad | USD 1.3029 de aporte, **12/20/43** pagantes. |
| 50 % MX, 50 % EE. UU., sin Tax, mismos costos | USD 1.3181 de aporte, **12/19/42** pagantes. |
| PayPal micropagos, MXN doméstico / USD sin FX / USD con FX | USD 1.80/14.04, USD 1.81/13.98 y USD 1.73/13.41 respectivamente. La conversión cambia el resultado. |
| PayPal estándar, MXN doméstico / USD sin FX / USD con FX | USD 1.60/14.00, USD 1.54/13.87 y USD 1.48/13.31 respectivamente. La aprobación de micropagos requiere validación comercial. |

La comparación PayPal de cobros recibidos usa `(P - (P × r + fija) × 1.16) × (1 - 0.035 × 1.16)` solo en el escenario con FX. El modelo tarifario de micropagos y estándar queda igual alrededor de MXN 328.57 doméstico o USD 23.81 internacional. Tras un cupón de 40 %, se cobra el 60 % del precio, USD 1.194 o MXN 21 en el mensual propuesto. [PayPal, tarifas mexicanas](https://www.paypal.com/mx/business/paypal-business-fees)

Con los supuestos de 22 §5 y un cargo de disputa Stripe de MXN 150 más IVA, el cargo equivale a USD 9.67 y una disputa perdida de USD 1.99 implica USD 11.66 menos que conservar el cobro. A una tasa del 0.3 % son USD 0.035 por cobro en esa base. Los escenarios A/B/C/D del análisis costarían aproximadamente USD 186.51/125.43/120.40/139.52 por mil con esa base mexicana. Es una sensibilidad, que conserva DD-11 como decisión del dueño. VAMP cuenta disputas y alertas de fraude con exclusiones. [22 §5](22-politica-reembolsos-y-piratería-análisis.md) · [Stripe, VAMP](https://docs.stripe.com/disputes/monitoring-programs#vamp)

## Preparación técnica de X3 y X6

### X6. Inventario y verificación por plataforma

| Frente | Estado inspeccionado | Prerrequisito o evidencia de salida |
| --- | --- | --- |
| Lanzamiento y datos | macOS arm64 usa AppKit y `~/Library/Application Support/Ferimenty`. El CLI parte de `./data` o `--data-dir`. `host_lock = "auto"` usa `HOME`, con `.cache/ferimenty` fuera de macOS. El FS filtra componentes básicos y escribe mediante temporal y renombre. | Definir ubicación por usuario en Windows y Linux; conservar los overrides y probar la reapertura de proyectos existentes. Cubrir rutas con espacios, acentos y unidad en Windows, nombres reservados y reemplazo de archivos bajo la cuenta de uso. [Lanzador](../deploy/macos/Launcher.swift#L43) · [Composición](../crates/ferimenty/src/compose.rs#L49) · [FS](../crates/ferimenty-adapter-fs/src/lib.rs#L34) |
| Chromium y CDP | El autodescubrimiento reconoce rutas macOS y `chrome-headless-shell` sin sufijo `.exe`, con override explícito. El `.process_group(0)` incondicional impide compilar para Windows porque el método de Tokio 1.54.1 está tras `#[cfg(unix)]`. El cierre del grupo invoca `/bin/kill`. El HTML y sus recursos construyen URI `file://` a partir de rutas locales. | Descubrir el navegador por plataforma y construir URI válidas. Capturar PNG y comprobar el cierre de sus procesos hijos tras completar o cancelar, manteniendo el aislamiento del navegador. [Detector](../crates/ferimenty-adapter-capture-chromium/src/lib.rs#L60) · [Cierre](../crates/ferimenty-adapter-capture-chromium/src/lib.rs#L184) · [Captura](../crates/ferimenty-adapter-capture-chromium/src/lib.rs#L365) · [Tokio fijado](../Cargo.lock#L2757) |
| Medios | El adaptador comprueba el filtro `subtitles` de libass. El descubrimiento de FFmpeg y FFprobe usa `PATH.split(':')` y nombres sin `.exe`, incluso al buscar FFprobe junto a FFmpeg explícito. `fake` sustituye captura y ensamblado. | Usar la separación nativa de `PATH`, resolver ambos binarios y registrar las versiones y huellas de los que se redistribuyan. Interpretar X6(b) con `media` para guion y voz simulados y Chromium y FFmpeg reales. Conservar PNG, MP4 H.264/AAC y verificación de 8 escenas, duración con tolerancia de un fotograma y subtítulos. [FFmpeg](../crates/ferimenty-adapter-ffmpeg/src/lib.rs#L61) · [fake](../deploy/profiles/fake.toml#L9) · [media](../deploy/profiles/media.toml#L9) |
| TTS | macOS depende de `say` y `afconvert`. `main` tiene el cliente HTTP y el contrato del sidecar. `slice/docker` incorpora eSpeak NG para el smoke Linux. | Una narración real con WAV no vacío y alineación calculable en cada SO. SAPI5 queda como candidato Windows. eSpeak NG sirve para la prueba técnica Linux. El motor distribuido y las voces requieren comprobación de licencia y prueba auditiva según el [doc 12](12-voces-incluidas.md). [TTS macOS](../crates/ferimenty-adapter-tts-say/src/lib.rs#L25) · [Contrato HTTP](../tools/tts-sidecar/README.md) |
| MCP y secretos | Existe stdio. MCP HTTP guarda un token en archivo local con chequeo 0600 en Unix. Keychain, Credential Manager y Secret Service o alternativa cifrada son diseño LIC-02. | Pasar un cliente stdio por SO. Con C5, comprobar acceso al almacén bajo la cuenta de uso, persistencia tras reinicio, ausencia de secretos en claro y respuesta cuando el almacén esté bloqueado o no esté disponible. [Transportes](../crates/ferimenty-adapter-mcp/src/transport.rs#L18) · [LIC-02](19-antiingenieria-inversa-y-mcp.md#L411) |
| CI e instalación | Hay script local y resultados históricos en macOS, con ambos ejecutables arm64 presentes en los bundles locales inspeccionados con `file`. `main` carece de matriz versionada, paquetes nativos Windows y Linux y pruebas documentadas en Windows. | Matriz nativa con pruebas Rust, medios y stdio, más instalación y desinstalación en Windows limpio por el dueño (Q22). Registrar commit, SO y arquitectura, perfil, herramientas, resultados, artefactos y limitaciones. [CI](../scripts/ci.sh#L12) · [Bundle macOS v6 y v4](../deploy/macos/README.md#L35) · [X6](18-plan-suscripcion-referidos-y-proteccion.md#L1073) |

Comandos de aceptación futura desde la raíz, con dependencias instaladas y las correcciones de plataforma integradas. `--min-scenes 8` ajusta el umbral del verificador. Su salida `scenes` debe ser exactamente `8`. El runner Bash existente elige `dev-mac` para `--profile real` y su verificador conserva el mínimo de 15 escenas para `media`, por eso se llama al CLI y al verificador por separado. [Flags del CLI](../crates/ferimenty/src/main.rs#L100) · [Cliente stdio](../scripts/mcp-smoke.mjs#L13) · [Verificador](../scripts/verify-render.py#L205) · [Runner](../scripts/e2e.sh#L69)

Linux (shell POSIX, ajustar `FERIMENTY_CHROMIUM` a la ruta instalada):

```sh
cargo test --locked --workspace
cargo build --locked -p ferimenty
node scripts/mcp-smoke.mjs --profile fake --bin target/debug/ferimenty
ferimenty_x6_data=$(mktemp -d "${TMPDIR:-/tmp}/ferimenty-x6.XXXXXXXX")
FERIMENTY_CHROMIUM=/usr/bin/chromium target/debug/ferimenty run --profile media --data-dir "$ferimenty_x6_data" --prompt 'Una historia corta sobre hábitos' --seconds 30 --nodes 8 --force-approve
python3 scripts/verify-render.py "$ferimenty_x6_data" --min-scenes 8
```

Windows (PowerShell, ajustar el ejecutable a la instalación de prueba y habilitar FFmpeg con libass y FFprobe en `PATH`):

```powershell
cargo test --locked --workspace
cargo build --locked -p ferimenty
node scripts/mcp-smoke.mjs --profile fake --bin .\target\debug\ferimenty.exe
$FerimentyX6Data = Join-Path ([IO.Path]::GetTempPath()) ('ferimenty-x6-' + [guid]::NewGuid())
$env:FERIMENTY_CHROMIUM = 'C:\Program Files\Google\Chrome\Application\chrome.exe'
.\target\debug\ferimenty.exe run --profile media --data-dir $FerimentyX6Data --prompt 'Una historia corta sobre hábitos' --seconds 30 --nodes 8 --force-approve
py -3 scripts/verify-render.py $FerimentyX6Data --min-scenes 8
```

### X3. Comprobación preparatoria y alcance de Docker

- `main` en `35a87fa` carece de `deploy/cloud/`, del contrato C1 y del servicio Cloud. La rama `slice/docker` (`dbfe5e4`, base `b125c93`) conserva Compose, perfiles y sidecar del núcleo de uso privado con SQLite/FS. El 18 de noviembre registró validación de Compose, build release Linux arm64 con filtro `subtitles` y voz eSpeak NG WAV mono de 22 050 Hz y 3.081 s. Quedan por verificar captura, ensamblado, HTTP y descarga, persistencia, Ollama CPU, Linux amd64 y VPS real. En esta revisión `uname -sm` dio Darwin arm64. `docker version` y `docker ps -a` informaron que no existe el socket del daemon `desktop-linux`. Estaban presentes el CLI 29.9.2 y Docker Compose v5.6.1. Reproducción estática con `git show slice/docker:docs/16-docker-vps.md` (líneas 55–89) y `git show slice/docker:deploy/docker/compose.yaml` (líneas 3–35 y 89–100).
- La rama permite el listener de contenedor mediante opt-in y con MCP HTTP deshabilitado. Compose publica en loopback del host y usa HTTP en la red interna. El router del núcleo conserva la comprobación de `Host` y `Origin` de un servicio local. La rama sirve para preparar el smoke Linux con voz y medios. Para Fase W quedan proxy con frontera de confianza explícita, mTLS por enlaces internos, autorización por usuario, aislamiento del navegador y medición en VPS. La rama usa Chromium con `--no-sandbox` en un contenedor restringido. Al adaptar el Dockerfile a la rama actual, comprobar los recursos embebidos, las versiones de runtime y repetir los smokes con el contrato v8. [Listener actual](../crates/ferimenty/src/serve.rs#L12) · [Router](../crates/ferimenty-adapter-http/src/lib.rs#L103) · [TLS](06-plan-de-seguridad.md#L417)
- Antes de C1, X3 puede preparar el diagrama y mapa de puertos del host Cloud, la matriz de accesos y secretos, el procedimiento de backup cifrado externo y restauración, los criterios de observabilidad y un plan de smoke aislado con datos sintéticos. En un entorno local aislado con daemon, `docker compose -f deploy/docker/compose.yaml config --quiet` desde `slice/docker` y el smoke de su `docs/16-docker-vps.md` sirven para comprobar el empaquetado privado. Tras generarlo, conservar un MP4 descargado por HTTP y un registro de recreación del servicio con el volumen intacto. La evidencia de X3 Cloud requiere su propio servicio, datos y TLS.
- Para X3 Cloud, restaurar Mongo en un entorno aislado y medir RPO 24 h y RTO 2 h propuestos. Comprobar la alerta por backup de más de 26 h, la de caducidad TLS, la renovación y permisos. Antes de reabrir, unir lápidas y revocaciones actuales con el volcado y reconciliar Stripe, eventos y ledger para evitar restaurar derechos revocados o repetir efectos de pagos y canjes. El procedimiento necesita una fuente durable para lápidas y revocaciones posteriores al backup, credenciales de backup de escritura append-only y accesos separados para restauración y retención. La verificación de estados y alertas de negocio depende de C1 y X1/X2. [05 §11](05-modelo-datos-mongodb.md#L1229) · [Alertas](18-plan-suscripcion-referidos-y-proteccion.md#L945) · [X3](18-plan-suscripcion-referidos-y-proteccion.md#L1070)
- Preparar la custodia documental sin generar llaves reales. Q12 confirma quién custodia y recupera la raíz Ed25519 de licencias fuera de línea. Inventariar por separado CA interna y hojas TLS, llaves en línea de servicio, clave minisign de publicación, clave de actualizaciones y secretos de firma de plataforma. (Superado por DD-14: no hay firma oficial; las comprobaciones de SHA-256 y minisign de RE-40..RE-45 son permanentes y no hay secretos de firma de plataforma.) [DD-9](18-plan-suscripcion-referidos-y-proteccion.md#L24) · [Q12](18-plan-suscripcion-referidos-y-proteccion.md#L49) · [RE-42](19-antiingenieria-inversa-y-mcp.md#L498)

## Verificación de esta revisión

Perfil documental y estático del árbol local. Reproducción desde la raíz:

```sh
rg -n 'DD-|CA-|Q-0|Q-1|FRL1|FTK1|RE-17|AUT-06|AUT-07|C6' docs/18* docs/19* docs/06*
rg -n 'aceptaciones|instalacion_eliminada|TTL' docs/05*
rg -n 'http_router|authenticate|include_dir!|SemaphoreGate' crates
git diff --check
```

## Preguntas nuevas para el dueño

- Cuando una instalación o cuenta recibe un pase de un día o tres días premium por un referido, ¿ese beneficio también debe habilitar generación sin conexión durante su vigencia? La propuesta provisional concede lease offline a la suscripción pagada y conserva las funciones premium en línea para el premio temporal. [H-05](#h-05--el-lease-necesita-claims-y-vigencias-propias)

- **[Sin objeto por DD-14: no hay artefacto firmado.]** Si el lanzamiento pagado se anuncia únicamente para macOS, ¿se puede abrir el cobro con el artefacto macOS firmado y notarizado mientras Windows sigue fuera de la oferta? Esta aclaración se puede diferir hasta fijar el alcance del primer lanzamiento pagado. [H-12](#h-12--los-criterios-históricos-de-firma-pueden-abrir-el-cobro-antes-de-dd-9)

- ¿La renovación anual olvidada sin uso debe ser una excepción voluntaria? Si se conserva, falta fijar qué actividad la invalida cuando los recibos del lease aún no se han sincronizado. [H-15](#h-15--las-excepciones-de-reembolso-necesitan-rutas-propias-incluso-tras-un-cierre)

- Si el aviso de renovación falla o rebota antes del plazo aplicable, ¿se aplaza o desactiva esa renovación y qué canal alterno puede utilizarse? Resolver antes de activar la renovación automática junto con operaciones y el abogado. [H-14](#h-14--falta-unir-el-consentimiento-el-importe-final-y-el-aviso-de-renovación)
