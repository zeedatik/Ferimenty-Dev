# Cambios que exige CLOUD-C1 en otros documentos

C1a **no edita** docs 05, 18, 19, 20, 21, 22 ni el README (otro agente edita 18/19/21 por DD-14). Esta lista es lo que el orquestador debe integrar cuando el dueño acepte las propuestas de [`CLOUD-C1.md` §8](CLOUD-C1.md#8-decisiones-pendientes-del-dueño). Prioridad: **A** antes de congelar C1, **B** antes de implementar, **C** limpieza.

## docs/18 - Plan de suscripción

| Prio | Sección | Cambio |
|---|---|---|
| A | CA-1, CA-3, CA-4 (tabla «Contradicciones abiertas») | Marcar la recomendación como adoptada en el contrato (A, B, 15 min / 12 h) **pendiente del dueño** (PD-1..PD-3). Cerrar cuando decida |
| A | §7.4 (diagrama y notas) | Sustituir TTL de 6 h/12 h por 15 min (`exp_activacion`) y 12 h desde la **primera** activación (`cierre_hasta`); añadir estados `expirado_sin_activar`, `expirado_activado`; añadir `POST /v1/tickets/{tid}/anular` y `GET /v1/tickets/{tid}`; explicitar reintento idempotente y pasos que consumen |
| A | §5.4 (tabla de colecciones) | Reemplazar por las 29 colecciones de `cloud-mongo-schemas/`: `usuario_id` → `cuenta_id`/`sujeto_id`+`sujeto_tipo`; `eventos_pago` → `eventos_webhook` (estados `pendiente/en_proceso/aplicado/fallido/descartado`, `efectos[]`, `clave_economica`); añadir `facturas`, `disputas`, `cupones`, `creditos`, `lista_revocacion`, `integridad_obs`, `senales_tmp`; `ciclos_referido` se pliega en `canjes.ciclo` + `cupones`; `dispositivos.banderas` y `instalaciones.banderas_integridad` → `integridad_ultima` + `integridad_obs`; `ledger_uso` con `fuente`, `delta`, `repone_asiento_id` y tipos `ticket_activado/ticket_expirado/ticket_repuesto/migracion/recibo_offline`; `licencias` con `alcance`, `bundle_max`, `gracia_s`, `llave_lease_hash`, `derechos_version`; `suscripciones.estado` → `estado_proveedor` + `proximo_aviso`. Quitar la frase «sin transacción»: el contrato **exige transacciones** |
| A | §7.5 | Alta: aceptaciones por documento y `mayoria_edad` separada; 410 para instalación eliminada; recibo firmado y constancia posterior; 5 altas = altas **nuevas**; la cifra de 20 videos es ilustrativa |
| A | §7.6 y tabla de endpoints | Sustituir por el OpenAPI (57 operaciones); `POST /v1/app/token` incluye la fusión atómica (H-07) y devuelve `fusion` |
| A | §9.3 y §9.7bis | Claims del lease (`alcance`, `bundle_max`, `fuente_hasta`, `gracia_s`, dos claves de dispositivo); **fórmula única de `exp`** con una sola gracia; lease de 7 días para riesgo; promo sin offline (PD-6); `403 licencia_revocada` obliga a borrar la autorización local |
| A | §10.4, §10.5, §10.6 | Reescribir el webhook como trabajo durable (persistir antes de 2xx, lease, backoff, outbox, reconciliación completa); diagrama de §10.5 con persistencia previa; tabla §10.6 con facturas pagadas, P1..P8 y estado del reembolso/disputa; «Reembolsada: No desde la fecha» → «solo si la ruta extingue el derecho» |
| A | §10.9 | Rutas de reembolso (H-15); consentimiento: 6 casillas de aceptación + privacidad informativa (no «siete casillas»); ligar `ctx.intento_id`; confirmación firmada; aviso por ciclo con rebote → aplazar (PD-11) |
| A | DD-9, DD-13, «Firma: decisión pendiente», §9.12, §13 (#17, #18), §14, S30 | **DD-14**: no habrá firma de código de la app; el cobro no depende de ella; integridad = servidor + SHA-256 + minisign. Retirar la firma como requisito previo al cobro y el cálculo de equilibrio «con Apple/Store/OV» como escenario de referencia (conservarlo como histórico). Redefinir `unsigned_build` y `sig_invalid` (ver 19) |
| B | §7.1 (Q-xx) | Asignar Q-10 → X1, Q-11 → C1/C4b/C5, Q-12 → C2/C6; el límite gratis web es subconjunto del total diario; créditos en **semicréditos** (low 2, medium 3, high 4; tope premium web 80) |
| B | §8.3, §8.7 | Reglas de fusión (H-07): canjes heredados, recompensas migran una vez, código retirado con `redirige_a`, aporte solo con ticket `completado` en servidor, hash compartido no es prueba (comunicación en `/v1/referidos/estado`) |
| B | §8.2 («Elegir el día») | «día de cuota local» → **día UTC** (H-19) |
| B | §6.8 / CA-6 | Unificar letras de opciones; corregir el peor caso de la opción C por esfuerzo; ventana mensual anclada en `periodo_inicio`; cola de 10 activos aparte |
| B | §6 (economía) | Recalcular con precios MXN 35/269 y tarifas MXN, IVA sobre comisiones, comisión retenida en reembolsos; margen operativo vs flujo de caja (H-16); OXXO fuera, PayPal solo interfaz |
| B | §12.2 y §12.3 | Añadir C6 a la tabla/diagrama/olas (dependencia `C1 + base X1 → C6 → C5 E2E`); hito final: «C1 define, C2/C3 deciden, C6 compone»; `x-owner` del OpenAPI como fuente |
| B | §10.8 | Máscara: retención 90 d con `integridad_obs` (TTL) y lectura con vencimiento; copias ≤ 35 d (PD-9); `huella_tarjeta_hmac` según Q24 (PD-4) |
| C | §15/§16 | Q24: recomendación «conservar» pasa a PD-4; nuevas preguntas PD-5..PD-12 |

## docs/19 - Anti-ingeniería inversa y MCP

| Prio | Sección | Cambio |
|---|---|---|
| A | RE-17 | Posiciones de bit fijas v1 (`sig_invalid`=0, `pack_hash_mismatch`=1, `debugger_seen`=2, `dyld_env`=3, `clock_tamper`=4, `unsigned_build`=5) y versión; con DD-14, `sig_invalid` = firma minisign del manifiesto/paquete; `unsigned_build` = build/hash fuera del manifiesto oficial. Alinear con C1b |
| A | RE-07, RE-08, RE-13, RE-19, RE-40..RE-45, §7.4, QP-01 | DD-14: sin firma de código; mantener RE-13/RE-16/RE-40..RE-45 como la defensa; quitar los umbrales «10/25 pagantes» como disparadores de firma |
| A | LIC-04 | Ticket: `exp` = 15 min; cierre 12 h en la respuesta de activación; reintento idempotente por `Ferimenty-Operation`; segunda operación 409 |
| A | LIC-05, LIC-17, LIC-18 | Reposición solo en fuente y periodo originales; lease con `alcance`, una gracia y tope 35 d; banner al menor de dos vencimientos |
| B | LIC-10 | Reglas de fusión instalación → cuenta |
| B | LIC-12, LIC-15 | Señales con `origen cliente/servidor`; la integridad sola nunca basta (ya) |
| B | MCP-09, MCP-25 | Aprobación ligada a principal+acción+`accion_hash`+ámbito+vencimiento ≤ 120 s, consumida atómicamente; validar identidad y objeto por acción también en stdio; tabla de herramientas de `CLOUD-C1 §H-13` |
| B | QP-04 | Cerrada por DD-11 como propuesta (referencia cruzada) |

## docs/21 - Pagos, fiscal y firma

| Prio | Sección | Cambio |
|---|---|---|
| A | §0.5, §4 (firma), §5 | DD-14: eliminar la recomendación/condición de firma previa al cobro; conservar el análisis de costos como histórico |
| B | §1-§3, §6.9 | Capacidades por proveedor (H-16): Managed Payments, MCC de OXXO, PayPal micropagos/FX/disputas |
| B | §2.7 | El sitio sigue siendo requisito de Stripe; añadir «la app no está firmada» sin aviso condicionante de cobro |

## docs/22 - Reembolsos y piratería

| Prio | Sección | Cambio |
|---|---|---|
| A | §7-§8 | Rutas de H-15; renovación olvidada deshabilitada por defecto (PD-12); textos de casillas y avisos con importe final y descriptor; sin ejemplos con divisa/fechas fijas |
| B | Argentina | Corregir la referencia derogada (Disposición 954/2025 y 3/2026) y revisar el precedente europeo (doc 20 H-15) |

## docs/05 - Modelo de datos

| Prio | Sección | Cambio |
|---|---|---|
| A | §3.21 `aceptaciones` | `sujeto_tipo`: `usuario` → `cuenta`; añadir acciones `pago_confirmado`, `aviso_renovacion_*`, `instalacion_eliminada`, `cuenta_cerrada`; `ctx.intento_id`; índices parciales de intento y de lápida; ejemplo con `cuenta_id` (hoy `usuario_id`) |
| A | §3.20 | `obligatorio_en`: `ejecucion_inmediata` condicional; `mayoria_edad` documento propio en `instalacion` |
| B | §10 y 06 PRX-05 | «No se persiste IP» matizado por DD-5: solo HMAC en `senales_tmp` |
| B | §11 | Journal externo append-only de lápidas, revocaciones y reembolsos; procedimiento de restauración con `modo_restauracion` (H-11) |

## docs/06 - Seguridad

| Prio | Sección | Cambio |
|---|---|---|
| B | AUT-06/07/09, ADM-05, §12.2 de 18 | Precedencia: 429 solo por red antes de consultar cuentas; límites por cuenta silenciosos; ADM-05 entre los criterios de X1; revocación de sesiones y vínculos al cambiar credenciales |

## docs/20 y README

| Prio | Sección | Cambio |
|---|---|---|
| C | doc 20 «Resoluciones» | Añadir referencia a `docs/contratos/CLOUD-C1.md` por hallazgo; marcar H-12 como superado por DD-14 |
| C | README «Estado de la documentación» | Enlazar `docs/contratos/CLOUD-*.md`, `cloud-api.openapi.yaml`, `cloud-mongo-schemas/`, `cloud-state-machines.md`; CA-1/CA-3/CA-4 como «propuesta en C1, pendiente del dueño»; DD-14 |
| C | doc 20 H-21 | Sin cambios: la línea base sigue válida; añadir que `ferimenty-licensing` (C1b) ya existe en paralelo |
