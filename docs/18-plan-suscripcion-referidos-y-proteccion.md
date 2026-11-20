# 18 - Plan de suscripción, referidos y protección

> Alcance: SOLO PLANEACIÓN. Este documento no implementa nada ni modifica código ni otros documentos (salvo las filas del README y la reconciliación con el doc 19). Fecha: **2026-11-19**. Complementa 04 (arquitectura), 05 (datos), 06 (seguridad), 09 y 13 (legal y menores), 10 (costos, correo, VPS) y 11 (modo local y MCP). Protección profunda del cliente y del MCP: [19](19-antiingenieria-inversa-y-mcp.md), **reconciliado con este documento** (mismos nombres de campos, IDs y valores; §9.13 mapea sus controles).
>
> Marcas: **[VERIFICADO fuente, 2026-11-19]** = página oficial leída ese día (las comisiones cambian; reconfirmar antes de cobrar). **[ESTIMACIÓN]** = cálculo o supuesto propio. **[PREVIO]** = conocimiento previo, no re-verificado hoy. **[D]** = decisión tomada en este plan (el dueño o Codex pueden corregirla). **S#** = supuesto numerado (§15). **Q#** = pregunta que solo el dueño puede responder (§16). **CA-n** = contradicción abierta entre este plan y el doc 19 que decide el dueño (sección siguiente). Ojo: `Q-01..Q-09` (con guion) son las reglas del motor de cuotas (§7.1), no preguntas.


---

## Instrucciones para Codex

**Qué leer, en este orden:** (1) este documento completo (18); (2) [19](19-antiingenieria-inversa-y-mcp.md) (controles `LIC-xx`, `MCP-xx`, `RE-xx`; §9.13 de este plan los mapea); (3) [05](05-modelo-datos-mongodb.md) y [06](06-plan-de-seguridad.md) (datos y seguridad que X1 y X3 implementan). Contexto opcional: [10](10-almacenamiento-costos-y-proveedores.md) y [11](11-modo-local-y-mcp.md) §3 y §7.

**Qué te toca (X1..X5) y cuándo empezar:**

| Tarea | Estado | Espera a |
|---|---|---|
| X1 Auth de Cloud | **Empieza ya** (registro, login, A2F, límites, CAPTCHA, hash de IP, registro de dispositivos) | Los endpoints de licencias, tickets y llaves esperan al contrato **C1** y a la decisión **CA-3** (quién los escribe) |
| X2 Stripe | Espera | **C1** (`suscripciones`, `derechos`, `eventos_pago`) y **Q1** (país de Stripe) |
| X3 Despliegue y operaciones | **Parcial ya** (VPS, Mongo, TLS, secretos, backups) | X1/X2 para alertas de fraude; **Q12** para la custodia de la raíz |
| X4 Legal y pantallas | **Legal ya**; pantallas esperan | **C1, C2 y C3** (contratos y motores) |
| X5 Revisión crítica | **Empieza ya** | Nada |

**Qué debes devolver:** una **revisión crítica de lo que se te pasó** (docs 18 y 19, incluidas las `CA-n`, los números de §6 y el reparto de §12) en un archivo nuevo, `docs/20-revision-codex-plan-suscripcion.md`, con hallazgos agrupados por severidad (**crítico, alto, medio, bajo, informativo**). Cada hallazgo lleva: ID (`H-n`), sección afectada, descripción con evidencia, riesgo, propuesta (aceptar, cambiar o preguntar al dueño) y, si aplica, la `CA-n`, `S#` o `Q#` relacionada. Cierra con una lista de preguntas nuevas para el dueño, sin repetir las de §16.

**Reglas:** no edites los docs 18 ni 19 (propón los cambios en el 20); no cambies las reglas del dueño (§3.1, §8.1); no implementes antes de que exista C1; escribe solo en las áreas que posees (§12.2).

---

## Contradicciones abiertas

Contradicciones de fondo entre este plan y el doc 19 que **no se decidieron al reconciliar**: el dueño elige. Mientras tanto, el texto de ambos documentos sigue la opción marcada «vigente» y lleva la marca `[CA-n]`.

| ID | Tema | Opción A | Opción B | Recomendación |
|---|---|---|---|---|
| CA-1 | Cuándo se acuña el ticket `video` y qué cuenta como video | **(vigente, este plan §7.1 Q-02, §11)** Un ticket `video` por proyecto (`proyecto_ref`), emitido al primer paso que necesita activos P1 (guion con prompts del autor, escenas o ensamblado). Cuenta una unidad al emitirse; se devuelve si vence sin activar. Re-ensamblar o exportar con el ticket vigente no cuenta | (doc 19 original §3.2) El ticket se acuña solo al llegar a `assemble_video` o al ensamblado de `run_all`, con reserva y cierre; las etapas previas no consumen cuota | **A.** El compilador de escenas necesita las llaves P1 antes del ensamblado, así que B obligaría a entregarlas sin ticket o a partir el paquete en dos; además B permite gastar LLM y escenas sin cuota |
| CA-2 | Generación sin conexión | **(vigente)** Lote de tickets prefirmados (premium hasta 6, gratis hasta 2, válidos 72 h) y, para poder generar, sus llaves de contenido selladas al dispositivo y guardadas hasta 72 h | (doc 19 LIC-07 / QP-03) Sin generación sin red: la gracia de 72 h solo permite editar, consultar y exportar; sin lote en el MVP | **A solo para premium y lote de 3**, llaves selladas a `clave_cifrado`, un uso y borrado al vencer; gratis sin lote (B). Así el costo de la fuga es acotado y el premium no pierde trabajo por una caída de Cloud |
| CA-3 | Quién implementa en Cloud los endpoints de licencias, tickets, llaves y revocación (hueco de reparto) | Ampliar **X1 (Codex)**: +2 puntos (Codex 21, Claude 20 ≈ 49/51) | Nueva tarea **C6 (Claude)**: +2 puntos (Claude 22, Codex 19 ≈ 54/46) | **A.** El servicio Cloud es de Codex y consume los crates `ferimenty-entitlements` y `ferimenty-referrals` de Claude; mantiene el reparto ≈ 50/50 |
| CA-4 | Caducidad del ticket | **(vigente, §7.4)** `emitido` expira a las 6 h sin activar; `activado`, a las 12 h sin cierre | (doc 19 original LIC-04) `exp` ≤ 15 min y reserva de 15 min sin recibo | **15 min para activar** (se activa al iniciar), 12 h para cerrar y 72 h solo en tickets prefirmados. Reduce la ventana de intercepción sin cortar videos largos |

Resueltas **sin** decisión del dueño (solo redacción): día de cuota por zona de la cuenta (no UTC), 2 dispositivos gratis (no 1), AES-256-GCM, nombres de campos (`tid`, `did`, `jti`, `sub`), `completar` en lugar de «recibo»; el detalle está en [19 §0.3](19-antiingenieria-inversa-y-mcp.md).

---

## 0. Resumen ejecutivo

1. **Precio recomendado: Premium USD 1.99/mes o USD 14.99/año** (equivale a 1.25/mes, 37 % menos). Gratis: 4 videos al día, regeneración limitada, esfuerzo solo `low` y `medium`. [D]
2. **El precio mensual de 1-2 USD es viable solo con Stripe directo**: la tarifa fija por cobro pesa 15-20 % a USD 1.99 (§6.1). Con un «merchant of record» (MoR) como Paddle o Polar (5 % + USD 0.50) se pierde ~30 % del cobro mensual; Lemon Squeezy cierra el 2027-03-31. Los MoR solo salen a cuenta en el plan anual (~8 %).
3. **Autoridad en el servidor**: nace un servicio externo **«Ferimenty Cloud»** (cuentas, A2F, suscripción, cuotas, referidos, licencias y tickets), en un **VPS pequeño separado** del VPS de IA, con **Mongo propio** (replica set de un nodo + backups cifrados). **Atlas M0 se descarta para producción** (sin backups estables, 512 MB, 100 ops/s, pausa a los 30 días sin conexiones; §5.2). El cliente (web o local) nunca decide cuotas: pide **tickets de un solo uso** firmados.
4. **Infraestructura por fases**: Fase A (solo Cloud + app local, costo fijo ~USD 7/mes, punto de equilibrio **~6 pagantes**) y Fase B (añade el VPS de IA para la web, ~USD 53/mes, equilibrio **~42 pagantes**). La Fase B se abre al cruzar un umbral de pagantes (§6.7). [ESTIMACIÓN]
5. **«Ilimitado» honesto**: sin tope en la app local (el cómputo lo pone el usuario); en la web, **40 créditos de servidor al mes** (≈ 40 videos `low`, 26 `medium` o 20 `high`) y se comunica como «uso creativo generoso» (§6.6).
6. **Referidos**: reglas del dueño aplicadas literalmente, con antifraude (canje «elegible» solo si el invitado verifica correo, espera 24 h y completa un video por ticket) y topes (§8).
7. **Protección local**: honestidad primero. Un binario local no es inviolable. Se mueve el valor al servidor: licencia Ed25519 vinculada a dispositivo, tickets de un solo uso, ledger en servidor y **activos internos (P1) cifrados cuyas llaves solo entrega el servidor al activar el ticket** (§9). El MCP se trata como superficie hostil (§9.8) y los controles del doc 19 se mapean en §9.13.
8. **Reparto**: Claude C1-C5 (C4 = C4a + C4b), Codex X1-X5, ~50/50 por esfuerzo; empiezan ya C1 (fundacional), C2, C3, C4a, X1, X4-legal, X5 y parte de X3 (§12).

---

## 1. Glosario

| Término | Significado |
|---|---|
| Premium | Cuenta con derecho vigente de uso ilimitado (suscripción pagada o días regalados). |
| Gratis | Cuenta sin derecho premium vigente. |
| Derecho (entitlement) | Estado calculado en servidor: plan efectivo, esfuerzo máximo, fecha premium, bolsa de videos extra. |
| Licencia | Documento firmado (Ed25519) que declara los derechos de un usuario en un dispositivo por un plazo corto. Informativo: no es la autoridad final. |
| Ticket | Autorización firmada de **un solo uso** para un video (o una regeneración). Se emite antes de generar y descuenta el ledger. |
| Ledger | Libro de uso append-only en servidor; la fuente de verdad de «cuántos videos ya generó». |
| Código de referido | Cadena única por cuenta. Su tipo depende del estado del dueño al canjearlo: **premium-code (P)** o **free-code (F)**. |
| Pase de día | Derecho de 1 día premium que el dueño de un free-code activa cuando quiere. |
| Día de cuota | Día calendario según la zona horaria declarada de la cuenta y el **reloj del servidor** (S3). |
| Crédito de servidor | Unidad de cómputo web: `low` = 1, `medium` = 1.5, `high` = 2 (S12). |
| MoR | Merchant of record: el proveedor vende en nombre del dueño y gestiona impuestos (Paddle, Polar). |
| Señal antifraude | Dato mínimo efímero (IP hasheada con sal rotativa, huella de dispositivo propia). |
| Gracia | Ventana de **72 h** desde el último `iat` de la licencia en la que se puede editar, consultar y exportar sin conexión (§9.7). No amplía derechos. |
| Activos P0 / P1 | **P0**: lo que el LLM debe leer (esquemas, fichas, prompts de mentor); copiable por diseño. **P1**: internos (HTML/CSS, estilos, símbolos, prompts internos), cifrados en el paquete (§9.5). |

---

## 2. Decisiones tomadas (índice)

| ID | Decisión | Sección |
|---|---|---|
| D1 | Servicio externo «Ferimenty Cloud» como única autoridad de cuentas, derechos, cuotas y referidos | 4 |
| D2 | Cloud en VPS pequeño separado del VPS de IA; Mongo propio con backups; Atlas M0 solo dev/staging | 5 |
| D3 | Stripe directo (Checkout + Billing + Customer Portal + webhooks); MoR descartado salvo decisión fiscal del dueño (Q1) | 6 |
| D4 | Precios 1.99 mensual / 14.99 anual en USD; impuestos mediante Stripe Tax en modo sin código (0.5 %) | 6 |
| D5 | Tope web premium: 40 créditos/mes; local sin tope | 6.6 |
| D6 | Día de cuota por zona horaria declarada, reloj del servidor, cambio de zona 1 vez cada 30 días | 7.2 |
| D7 | Interpretación de «mismo tipo de código»: un P y un F en la vida (la estricta es un interruptor) | 8.2 |
| D8 | Videos extra del free-code al **invitado**; el dueño recibe 1 pase de día | 8.3 |
| D9 | Señales antifraude mínimas: IP hasheada con sal rotativa, TTL corto, sin perfilado (requiere aprobación del dueño) | 10.1 |
| D10 | Licencia `FRL1` Ed25519 de 48 h, vinculada a dispositivo; gracia sin conexión de 72 h; tickets prefirmados para ausencia de conexión (`[CA-2]`) | 9 |
| D11 | Los activos **internos (P1)** del pipeline viajan cifrados y su llave se entrega al activar el ticket; los que el LLM debe leer (P0) se sirven solo con licencia válida y se asumen copiables | 9.5 |
| D12 | Cuentas obligatorias también en la app local (cambia doc 11 §3) | 4.3 |
| D13 | Un único `EntitlementGate` en `ferimenty-app`; MCP con 24 herramientas clasificadas, ámbitos (también en stdio) y confirmación fuera de banda para acciones destructivas | 9.8 |
| D14 | Respuestas de Cloud firmadas, tiempo del servidor, revocación con `rev_epoch` y `min_version` | 9.3, 9.11 |
| D15 | Telemetría mínima de manipulación (banderas RE-17) dentro de las peticiones de ticket y licencia (requiere Q9) | 9.11 |
| D16 | Build y release endurecidos; firma Developer ID y notarización en macOS antes del primer cobro (Q13) | 9.12 |

---

## 3. Planes y reglas del negocio (las del dueño, literalmente)

### 3.1 Estructura de planes

| | **Gratis** | **Premium** |
|---|---|---|
| Precio | 0 | USD 1.99/mes o USD 14.99/año [D] |
| Videos | Máximo **4 al día** (día de cuota, §7.2) | Uso libre e «ilimitado» (local sin tope; web con uso justo, §6.6) |
| Regeneración de escenas | Limitada: **6 por video y 20 por día** [D, S10] | Libre (tope técnico anti-bucle: 100 por video) |
| Esfuerzo del guion (GUION-ESFUERZO) | Solo `low` y `medium` | `low`, `medium` y `high` |
| Control por IA | MCP con cualquier LLM o IA local, bajo los mismos límites | Igual, sin límites de negocio |
| Nube (IA integrada en el VPS, Fase B) | 1 video/día con prioridad baja [D, S11] | 40 créditos/mes, prioridad normal |
| Referidos | Sí (free-code) | Sí (premium-code) |

### 3.2 Mensajes de venta (borrador para X4)

- Titular: «Crea sin contar videos. Por menos de lo que cuesta un café al mes.»
- Gratis: «Empieza ya: 4 videos al día, sin tarjeta.»
- Premium: «Videos sin límite diario en tu equipo, esfuerzo `high` (guiones a fondo) y regeneración libre. USD 1.99 al mes; o USD 14.99 al año (ahorras 37 %). Cancela cuando quieras.»
- Tope web (no suena a límite): «En la nube tienes 40 créditos al mes, suficientes para un video casi cada día. En tu app local, sin tope.»
- Referidos: «Invita y gana: tus amigos reciben 3 días premium y tú ganas hasta 40 % en tu próximo mes.»
- Mensaje al llegar al límite gratis (front y MCP): «Hoy usaste tus 4 videos. Se renuevan a las 00:00 (hora de tu cuenta). Con Premium sigues sin esperar.» Nunca amenazante ni con cuenta regresiva engañosa.

---

## 4. Arquitectura de autoridad

### 4.1 Componentes y confianza

```mermaid
flowchart LR
  subgraph cliente["Cliente (no confiable)"]
    APP["App local Ferimenty"]
    MCP["Servidor MCP local"]
    LLM["LLM externo (Claude, otro, local)"]
    FRONT["Front web"]
  end
  subgraph cloud["Ferimenty Cloud (autoridad, VPS pequeno)"]
    API["API HTTPS: auth, derechos, tickets, referidos"]
    DB[("Mongo propio")]
    SIGN["Firma Ed25519 + llaves de activos"]
  end
  subgraph ia["VPS de IA (Fase B)"]
    BACK["back web + workers LLM"]
  end
  STRIPE["Stripe"]
  MAIL["Resend + respaldo"]
  CAP["Turnstile / ALTCHA"]
  LLM -->|"herramientas MCP"| MCP
  MCP --> APP
  APP -->|"TLS, firma de dispositivo"| API
  FRONT -->|"TLS, sesion"| API
  FRONT --> BACK
  BACK -->|"mTLS: pide ticket"| API
  API --> DB
  API --> SIGN
  API <-->|"webhook firmado / API"| STRIPE
  API --> MAIL
  FRONT -.-> CAP
```

### 4.2 Principios

1. **El servidor decide**; el cliente solicita y presenta pruebas. Todo lo que el usuario (o una IA que lo ayude) pueda editar localmente es una *sugerencia*.
2. **Contadores, tickets, canjes, cupones y vigencia viven solo en el servidor** (ledger). Local queda: proyectos, medios, caché de la licencia (para mostrar estado), preferencias.
3. **Web = autoridad total**: el `back` web no genera sin ticket de Cloud; el worker recibe el ticket firmado (IPC-02/05 de 06).
4. **Local = autoridad parcial por diseño**: el valor se mueve al servidor (§9).
5. **Fallo cerrado para pagar, abierto con gracia para usar** (§9.7).

### 4.3 Cambios a documentos existentes que este plan exige (aprobación del dueño)

| Documento | Cambio |
|---|---|
| 11 §3, §12 | «Local sin cuentas, sin cuotas de negocio» pasa a **local con cuenta y tickets** (D12). Sin cuenta no se genera (sí se puede abrir y editar proyectos existentes). |
| 04 / 05 | «Todo en UN solo VPS» pasa a **dos hosts**: Cloud (identidad, derechos) y VPS de IA (proyectos, trabajos). `usuarios`, `credenciales`, `sesiones`, `tokens_verificacion`, `cuotas_uso` y `uso_eventos` se alojan en la BD de Cloud; `proyectos` y demás referencian `usuario_id`. Alternativa de un solo host: §5.3. |
| 05 §10 y 06 PRX-05 | «No se persiste IP»: se matiza con D9 (§10.1). |
| 09 / 13 | Pagos: edad contractual (MVP 18+, ya decidido), consumidor, devoluciones (X4). |
| 10 | Costos: añadir Cloud VPS, Stripe y el modelo de §6. |
| 11 §6.3, §7, LOC-07, LOC-11 | El token HTTP del MCP pasa a ámbitos y caducidad, TLS siempre y confirmación fuera de banda (MCP-02, MCP-03, MCP-09 del doc 19). `delete_project` hoy borra sin confirmar: corrección prioritaria (C4a). |

---

## 5. Dónde vive el backend y la base de datos de usuarios

### 5.1 Decisión [D]

**Ferimenty Cloud** = un servicio Rust (mismo estilo hexagonal) desplegado en **un VPS pequeño propio**, distinto del VPS de IA, con **MongoDB 7/8 como replica set de un nodo** (como en 05 §0.2) y backups cifrados fuera del host (05 §11). Motivo: el VPS de IA se satura por diseño (inferencia en CPU, doc 03: «saturación casi continua»); el login y la validación de tickets no deben depender de él. El tráfico de Cloud es ligero (decenas de requests por usuario y día).

### 5.2 Atlas M0 frente a Mongo propio

Límites reales de M0 **[VERIFICADO mongodb.com/docs/atlas/reference/free-shared-limitations, 2026-11-19]** y precios **[VERIFICADO mongodb.com/pricing, 2026-11-19]**:

| Dimensión | Atlas M0 (gratis) | Atlas Flex | Mongo propio en Cloud VPS |
|---|---|---|---|
| Almacenamiento | 0.5 GB (datos + índices, sin ampliar) | 5 GB | El del disco del VPS |
| Operaciones | 100 ops/s; el exceso se **encola y limita** | hasta 500 ops/s por tramos | Sin tope de plan |
| Conexiones | 500 | no verificado | Configurable |
| Transferencia | 10 GB entrada y 10 GB salida por 7 días | sin cargo de salida | Según VPS |
| Transacciones | La página no lista un límite (replica set de 3 nodos fijo) | no verificado | Replica set de 1 nodo (05 §0.2) |
| Backups | **Vista previa privada** (diario, 4 snapshots) cuando está habilitada; `mongodump` sin `--oplog` | no indicado en la página | `mongodump --oplog` + restic cifrado (05 §11) |
| Pausa | Se pausa tras **30 días sin conexiones** | no verificado | No aplica |
| Regiones | Subconjunto de AWS/GCP/Azure (la página no lista) | no verificado | La del VPS (UE recomendada, 10 §1.2) |
| Auditoría, cifrado con clave propia, peering, Performance Advisor | No disponibles | no verificado | Propios |
| Precio | 0 | USD 8-30/mes según ops/s | Incluido en el VPS |

Veredicto [D]: M0 **no sirve para producción** porque el ledger y las suscripciones son datos monetarios: sin backups estables y con 100 ops/s encolando, un pico en horario pico bloquearía el login y la emisión de tickets. Sirve para **desarrollo y staging**. Si el dueño no quiere operar Mongo: **Atlas Flex** (USD 8/mes base) tras verificar backups, región y límites en la página de Flex; no confirmado hoy. Mongo propio mantiene coherencia con 05, privacidad en UE y costo cero adicional.

### 5.3 Alternativa de un solo host [ESTIMACIÓN]

Ahorra ~USD 6/mes: todo en el VPS de IA con un grupo `cgroup` reservado (2 vCPU y 2 GB) para Cloud y Mongo. Riesgo: un job que sature memoria afecta el login. Solo para el beta cerrado de Fase A/B temprana.

### 5.4 Modelo de datos de Cloud (alcance de C1; detalle en el contrato)

Convenciones de 05 (UTC, `_id` ObjectId, `v`, validadores `$jsonSchema` estrictos). Colecciones **nuevas** (las de cuentas y sesiones ya existen en 05). Equivalencias con los documentos firmados: `usuario_id` = `sub` (opaco), `ticket_id` = `tid`, `dispositivo_id` = `did`, `cnf` = SHA-256 de `clave_publica`.

| Colección | Propósito | Índices clave | Retención/TTL |
|---|---|---|---|
| `suscripciones` | Espejo del estado Stripe: `usuario_id`, `stripe_customer_id`, `stripe_subscription_id`, `estado`, `plan` (`mensual`/`anual`), `periodo_fin`, `cancela_al_final`, `gracia_hasta`, `huella_tarjeta_hmac` | único `{usuario_id}`; único `{stripe_subscription_id}` | mientras exista la cuenta |
| `derechos` | Instantánea calculada: `plan_efectivo`, `esfuerzo_max`, `premium_hasta`, `fuentes[]`, `videos_extra`, `version` | único `{usuario_id}` | cuenta |
| `eventos_pago` | Idempotencia de webhooks: `stripe_event_id`, `tipo`, `recibido_en`, `estado`, `resultado` | único `{stripe_event_id}` | TTL 400 días |
| `cuotas_dia` | Contador por día local: `{usuario_id, dia_local}`, `videos`, `regen`, `creditos_web` | único `{usuario_id, dia_local}` | TTL 40 días |
| `ledger_uso` | Libro append-only: `tipo` (`ticket_emitido`, `ticket_completado`, `ticket_anulado`, `regen`, `bono`, `ajuste`), `ticket_id`, `idem`, `instante`, `dia_local`, `modo`, `esfuerzo`, `creditos` | único `{usuario_id, idem}`; `{usuario_id, instante}` | TTL 400 días |
| `tickets` | `ticket_id` (= `tid` de `FTK1`), `usuario_id` (= `sub`), `dispositivo_id` (= `did`), `tipo` (`video`/`regen`), `padre_ticket_id?` (de `regen`), `proyecto_ref`, `esfuerzo`, `modo`, `build_id`, `estado` (§7.4), `emitido_en`, `expira_en`, `llave_entregada_en`, `huella_ensamblado?`, `completado_en?` | único `{ticket_id}`; `{usuario_id, estado}` | TTL 35 días tras cierre |
| `dispositivos` | `dispositivo_id`, `usuario_id`, `clave_publica` (Ed25519, firma de peticiones), `clave_cifrado` (X25519, sellado de llaves), `creado_en`, `ultimo_uso_dia`, `build_id`, `banderas` (máscara RE-17), `revocado` | `{usuario_id}`; único `{clave_publica_hash}` | cuenta; máx. 2 activos gratis / 3 premium (S9) |
| `licencias` | Registro de `FRL1` emitidas: `jti`, `usuario_id`, `dispositivo_id`, `kid`, `iat`, `exp`, `rev_epoch`, `revocada` | único `{jti}`; `{usuario_id, dispositivo_id}` | TTL 60 días tras `exp` |
| `revocaciones` | Lista firmada de revocación: `rev_epoch`, `tipo` (`jti`/`did`/`kid`/`build`), `valor`, `motivo`, `creado_en` | `{rev_epoch}` | permanente |
| `codigos_referido` | Uno por cuenta: `codigo`, `usuario_id`, `creado_en`, `activo` | único `{codigo}`; único `{usuario_id}` | cuenta |
| `canjes` | `invitado_id`, `codigo`, `dueno_id`, `tipo` (`P`/`F`), `estado` (§8.4), `elegible_en`, `recompensa_invitado`, `recompensa_dueno`, `hash_senal` | único `{invitado_id, tipo}` (una vez en la vida por tipo) | cuenta + 13 meses |
| `recompensas` | `usuario_id`, `tipo` (`pase_dia`, `dias_premium`, `videos_extra`, `cupon_30`, `cupon_40`), `cantidad`, `estado` (`pendiente`/`activa`/`usada`/`caducada`), `caduca_en`, `origen_canje_ids[]` | `{usuario_id, estado}` | TTL 90 d tras cierre |
| `ciclos_referido` | Conteo del dueño premium: `usuario_id`, `ciclo`, `canjes_elegibles[]`, `cupon_id?` | único `{usuario_id, ciclo}` | 13 meses |
| `senales_tmp` | Contadores efímeros por hash de IP (§10.1) | único `{clave}` | **TTL 24 h (login) / 7 d (referidos)** |
| `llaves_servicio` | Registro de `kid` públicos de firma (licencias y tickets), llave de **actualizaciones** (distinta), fechas de rotación, llaves de bundles (cifradas) | único `{kid}` | permanente |
| `bundles_activos` | Metadatos de bundles cifrados: versión, hash, `esfuerzo_min` (P1: `low`; P1-premium: `high`), `kid_llave` | único `{version}` | permanente |

Validación: `$jsonSchema` por colección con enumeraciones cerradas de estado; el dominio Rust valida de nuevo. Los contadores se actualizan con `findOneAndUpdate` condicional y `$inc` (05 §6.3, sin transacción): p. ej. `cuotas_dia` solo incrementa `videos` si `videos < tope_efectivo`. Las operaciones multi-documento (canje que crea recompensas y actualiza el ciclo) usan transacción en el replica set.

---

## 6. Economía unitaria

### 6.1 Comisiones de la pasarela

Todas **[VERIFICADO stripe.com/{mx,us,ie}/pricing, 2026-11-19]** salvo lo marcado. Dependen del **país de la cuenta de Stripe del dueño (Q1)**; por eso se muestran tres cuentas posibles.

| Concepto | Cuenta México | Cuenta EE. UU. | Cuenta Irlanda/UE |
|---|---|---|---|
| Tarjeta nacional | 3.6 % + MXN 3.00 | 2.9 % + USD 0.30 | EEE 1.5 % + EUR 0.25; Reino Unido 2.5 % + EUR 0.25 |
| Tarjeta internacional | +0.5 % | +1.5 % | 3.15 % + EUR 0.25 |
| Conversión de divisa | +2 % | +1 % | +2 % |
| Stripe Billing (suscripciones) | 0.7 % del volumen Billing | 0.7 % | 0.7 % |
| Stripe Tax | Sin código: 0.5 %; API: MXN 9.43 por transacción (+MXN 0.94 por llamada sobre 10) | Sin código: 0.5 %; API: USD 0.50 | Sin código: 0.5 %; API: EUR 0.45 |
| Radar | Desde MXN 0.95 por transacción revisada | Desde USD 0.05 por transacción revisada; plan desde USD 10/mes | Desde EUR 0.05; desde EUR 10/mes |
| Disputa recibida | MXN 150.00 | USD 15.00 | EUR 20.00 (contestar: otros EUR 20, reembolsable si se gana) |
| Cobro mínimo | MXN 10 | USD 0.50 | EUR 0.50 |

Notas: (1) las comisiones de Radar, Billing y Tax en México excluyen IVA; el IVA sobre las comisiones de Stripe México es probable pero no verificado hoy [PREVIO] y se modela como 16 % sobre comisiones. (2) El cobro mínimo viene de docs.stripe.com/currencies [VERIFICADO, 2026-11-19]; las suscripciones admiten cobros de importe cero por cupones, pero los importes distintos de cero deben superar el mínimo: 40 % de 1.99 = 1.19, válido. (3) Si Stripe devuelve o no sus comisiones en un reembolso no está verificado [PREVIO: no las devuelve]; X4 debe confirmarlo antes de fijar la política de reembolsos.

**El efecto de la tarifa fija a precios de 1-2 USD** (Stripe EE. UU., tarjeta nacional, con Billing 0.7 % y Tax 0.5 %, cálculo propio):

| Precio | Comisión total | % del cobro | Neto |
|---|---|---|---|
| USD 0.99 | 0.341 | 34.4 % | 0.649 |
| USD 1.49 | 0.361 | 24.2 % | 1.129 |
| **USD 1.99** | **0.382** | **19.2 %** | **1.608** |
| USD 2.49 | 0.402 | 16.1 % | 2.088 |
| USD 2.99 | 0.423 | 14.1 % | 2.567 |
| **Anual USD 14.99** | **0.915** | **6.1 %** | **14.075** |
| Anual USD 19.99 | 1.120 | 5.6 % | 18.870 |

Con tarjeta internacional (+1.5 %): USD 1.99 pierde 20.7 % (neto 1.579); anual 14.99 pierde 7.6 %. Cuenta México con tarjeta nacional y IVA sobre comisiones: 15.3 % a USD 1.99 y 6.9 % a USD 14.99 (tipo de cambio supuesto 18 MXN/USD [ESTIMACIÓN]); con conversión del 2 %, 17.6 % y 9.2 %. Cuenta Irlanda (EEE, EUR 1 = USD 1.15 [ESTIMACIÓN]): 17.1 % y 4.6 %. **Stripe Tax por API a USD 1.99 costaría MXN 9.43 (≈ USD 0.52, 26 % del cobro): descartado**; solo modo sin código (0.5 %).

### 6.2 Alternativas

| Opción | Costo en USD 1.99 | Costo en USD 14.99 | Comentario |
|---|---|---|---|
| **Stripe directo** | ~19-21 % | ~6-8 % | El dueño es responsable de impuestos (IVA/ventas) y facturación. **Elegida** [D]. |
| Paddle (MoR) | 5 % + USD 0.50 = **30 %** [VERIFICADO paddle.com/pricing, 2026-11-19] | 8.3 % | Gestiona impuestos. La página sugiere contactar para productos de menos de USD 10 (precio a medida). Opción si Q1 revela que el dueño no puede gestionar impuestos. |
| Polar (MoR) | Starter 5 % + USD 0.50 (**30 %**) + 1.5 % tarjetas no EE. UU. + comisiones de pago de Stripe (USD 2/mes con retiros activos, 0.25 % + USD 0.25 por retiro); Pro (USD 20/mes) 3.8 % + 0.40; disputa USD 15 [VERIFICADO polar.sh/docs/merchant-of-record/fees, 2026-11-19] | ~8-9 % | México figura en la lista de países de retiro (según la página de países; confirmar en soporte). |
| Lemon Squeezy | 5 % + USD 0.50 [VERIFICADO lemonsqueezy.com/pricing, 2026-11-19] | 8.3 % | **Descartado: la propia página indica que ya no acepta altas y cerrará el 2027-03-31.** |
| Regalar tiempo (días premium) | Costo en efectivo 0 | 0 | Solo cuesta cómputo web en Fase B y reduce urgencia de pago; es la palanca de referidos (§8). |
| Paquetes prepago (p. ej. 3 meses) | Una tarifa fija en vez de tres | | Se descarta en el MVP: el anual ya diluye la tarifa fija. Revisar con datos (S16). |

Conclusión [D]: **Stripe directo, con el plan anual como ancla** (la tarifa fija pesa 6 % en vez de 19 %). Los MoR son un plan B fiscal, solo defendibles en anual.

### 6.3 Costos fijos

| Concepto | Fase A (Cloud + app local) | Fase B (+ VPS de IA) | Fuente |
|---|---|---|---|
| Cloud VPS pequeño | ~EUR 5 | ~EUR 5 | [ESTIMACIÓN]; 10 §1.1 no lista planes pequeños, verificar al comprar |
| VPS de IA (CX53 o similar) | 0 | ~EUR 30-41 (ref. 40 EUR todo incluido) | 10 §3.1, fuente secundaria 2026-11-17 |
| Backup externo | incluido en la referencia de 10 | ~EUR 3.2 (ya dentro de los 40) | 10 §3.1 |
| Dominio | ~EUR 1.25 | ~EUR 1.25 | [ESTIMACIÓN] (10) |
| Correo | 0 | 0 | Resend gratis: **100 correos/día y 3000/mes** [VERIFICADO resend.com/pricing, 2026-11-19]; con A2F en cada login el límite diario se cruza con ~50 inicios de sesión/día: respaldo de 10 §4.5 o Pro (USD 20/mes, 50 000) |
| CAPTCHA | 0 | 0 | Turnstile Free: gratis, 20 widgets, sin tope de verificaciones indicado [VERIFICADO developers.cloudflare.com/turnstile/plans, 2026-11-19] |
| Stripe: cuota fija mensual | 0 (pago por uso; sin Radar de plan) | 0 | [VERIFICADO] |
| **Total** (EUR 1 = USD 1.15) | **≈ USD 7.2/mes** | **≈ USD 53.2/mes** | [ESTIMACIÓN] |

### 6.4 Costo marginal por usuario según modo

| Modo | Cómputo | Costo marginal | Nota |
|---|---|---|---|
| App local + MCP | El equipo del usuario | **≈ 0** (solo ~decenas de peticiones al día a Cloud) | Premium «ilimitado» es gratis de servir |
| Web (Fase B) | VPS de IA | `F / videos_mes` ≈ EUR 0.02-0.03 por video (10 §3.2, [ESTIMACIÓN] con 3-6 videos/hora de 03 y 50 % de utilización, 1400-2100 videos/mes por VPS) | Un video de 60 s ocupa ~10-20 min de servidor (60/6 a 60/3) |
| Web, esfuerzo | `low` 1, `medium` 1.5, `high` 2 créditos (S12) | | Estimado de 14-17 min de LLM por escenas más 1.8 / 8 / 16.5 min de guion en Mac M1 (GUION-ESFUERZO, 15: N10 tardó 2508 s) |

### 6.5 Neto por pagante y punto de equilibrio

Neto mensual por pagante = mezcla 70 % mensual (1.579) y 30 % anual (14.99 con tarjeta internacional 13.851 / 12 = 1.154): **1.45**; menos reembolsos/disputas (≈ 0.10: 3 % de ingresos reembolsados y 0.3 % de disputas a USD 15) y variable (correo, uso web medio ≈ 0.08): **c ≈ USD 1.27 por pagante-mes** [ESTIMACIÓN].

`Equilibrio = F / c`: Fase A `7.2 / 1.27 = 5.7` ⇒ **6 pagantes**; Fase B `53.2 / 1.27 = 41.9` ⇒ **42 pagantes**. Sensibilidad en Fase B: a USD 2.49, 31 pagantes; a USD 2.99, 24.

### 6.6 Tope de «uso justo» en la web y cómo comunicarlo

El peor caso de un premium en web: 40 créditos × EUR 0.024 × 1.15 ≈ **USD 1.10**, por debajo del neto (1.27). Con 60 créditos serían USD 1.66 y se perdería dinero con cada usuario intensivo. Decisión [D]: **40 créditos/mes**, ventana mensual desde la fecha de renovación, sin acumulación, más el mecanismo dinámico de 10 §3.5 (si el sistema está ocioso, no se corta al usuario honesto). Comunicación: «uso creativo generoso en la nube» y «sin tope en tu app local» (§3.2). Al agotarse: sugerir la app local o, en el futuro, un paquete de créditos (S16). El tope se mide con el ledger (créditos) y el aviso sale al 80 %.

### 6.7 Escenarios

Supuestos: c = 1.27, 30 % de pagantes anuales, tarjeta internacional en parte. Fila de referidos: la proporción de pagantes que gana un cupón (30 %: 0.60 USD; 40 %: 0.80; mezcla 0.65) cada 3 meses. Margen = ingreso neto − cupones − costo fijo. **[ESTIMACIÓN: todas las conversiones son hipótesis, no medidas.]**

| Registrados | Conversión | Pagantes | Aporte neto/mes | Cupones (25 % ganan) | Margen Fase A (F=7.2) | Margen Fase B (F=53.2) |
|---|---|---|---|---|---|---|
| 20 | 10 % | 2 | 2.5 | 0.1 | **-4.8** | -50.8 |
| 50 | 6 % | 3 | 3.8 | 0.2 | **-3.6** | -49.6 |
| 50 | 10 % | 5 | 6.3 | 0.3 | -1.1 | -47.1 |
| 200 | 3 % | 6 | 7.6 | 0.3 | **+0.1** | -45.9 |
| 200 | 6 % | 12 | 15.2 | 0.7 | **+7.4** | -38.6 |
| 200 | 10 % | 20 | 25.4 | 1.1 | +17.1 | -28.9 |
| 1000 | 3 % | 30 | 38.1 | 1.6 | +29.3 | **-16.7** |
| 1000 | 6 % | 60 | 76.2 | 3.2 | +65.8 | **+19.8** |
| 1000 | 10 % | 100 | 127.0 | 5.4 | +114.4 | +68.4 |

Lectura honesta: con USD 1.99 el negocio ya sostiene la Fase A con ~200 registrados; la Fase B (web con IA integrada) solo se sostiene con ~1000 registrados y 5-6 % de conversión. **Por eso la Fase B no se contrata hasta tener ≥ 25 pagantes sostenidos dos meses o una lista de espera ≥ 400** [D, S17]. Hasta entonces la web es una página de producto y descarga de la app local.

Costo esperado de la generosidad: **días regalados** (3 días premium al invitado, pase de 1 día al dueño): efectivo 0; en web cuestan créditos de servidor (los días de regalo dan un tope de 3 créditos/día en la nube, S13). **Cupones**: máximo 4 por cuenta por año (S21): costo máximo por referente 4 × 0.80 = **USD 3.20/año**, comparado con un neto anual de 15-17 por referente. Un fraude de cinco cuentas falsas por un cupón de 0.60 es antieconómico para el atacante incluso sin controles; el riesgo real es el abuso de cómputo web, que se acota por el tope de 3 créditos/día.

---

## 7. Cuotas, derechos y tickets

### 7.1 Reglas del motor de cuotas (dominio puro, tarea C2)

| ID | Regla |
|---|---|
| Q-01 | Sin derecho premium vigente, máximo **4 videos** por día de cuota (suma de local, MCP y web). |
| Q-02 | El video se **cuenta al emitir el ticket**, no al terminar (evita iniciar muchos en paralelo). Un ticket anulado por fallo del sistema devuelve la unidad (§7.4). |
| Q-03 | El gratis solo obtiene tickets de `esfuerzo` `low`/`medium`; `high` requiere derecho `esfuerzo_max = high`. |
| Q-04 | Regeneración: 6 por video (por ticket) y 20 por día para gratis; premium libre con tope técnico 100 por video. Cada regeneración es un ticket `regen` hijo del ticket de video. |
| Q-05 | Días premium (referidos, pase de día) y suscripción se combinan por **unión**, no por suma: `premium_hasta = max(fuentes)`. |
| Q-06 | `videos_extra` (free-code, 2 al invitado) se consumen **después** de agotar los 4 del día; caducan a los 30 días; no se pueden usar con `high`. |
| Q-07 | En web, premium consume créditos (`low` 1, `medium` 1.5, `high` 2) con tope 40 por periodo; en días de regalo, 3 créditos/día. |
| Q-08 | Concurrencia: máximo 1 trabajo web activo + 2 en cola (06 CUO-01); en local, 1 ticket de video activo por dispositivo. |
| Q-09 | El tope efectivo del día se calcula en servidor con `derechos` vigentes al instante del ticket; un cambio de plan a mitad de día aplica desde ese instante, sin devolver ni quitar usos ya contados. |

### 7.2 Definición del «día» [D, Q2]

Día de cuota = fecha calendario en la **zona horaria IANA declarada de la cuenta**, calculada con el **reloj del servidor** (nunca el del dispositivo; sincronía NTP según 06 LOG-05). La zona se fija en el registro (propuesta del navegador, confirmable) y se puede cambiar **una vez cada 30 días**, con efecto desde el día siguiente (evita estirar el día moviendo la zona). Cambio de horario (DST): el día local puede medir 23 o 25 h; es aceptable. Alternativa si el dueño prefiere simpleza: día UTC (Q2); es el interruptor `modo_dia = utc`.

### 7.3 Qué se gestiona en servidor y qué queda local

| Dato | Dónde | Por qué |
|---|---|---|
| Contador de videos y regeneraciones del día | **Servidor** (`cuotas_dia`, `ledger_uso`) | Un contador local es editable (archivo, SQLite, memoria). Una IA ayuda a parchearlo en minutos. |
| Tickets, canjes, cupones, recompensas | **Servidor** | Dinero y fraude |
| Vigencia de suscripción | **Servidor** (Stripe → webhooks) | Fuente de verdad |
| Licencia firmada (copia) | Local, solo lectura | Muestra estado sin conexión; la autoridad sigue en el servidor |
| Proyectos, guiones, PNG, MP4 | Local (o VPS de IA en web) | Contenido del usuario; no es política de negocio |
| Cuántos videos «ya generó» para mostrar en la UI | Local, **derivado** de la respuesta del servidor | Solo presentación; no se usa para decidir |
| Llaves privadas de dispositivo | Local (llavero del sistema) | Prueba de posesión; no se sube |

### 7.4 Ciclo del ticket

```mermaid
stateDiagram-v2
  [*] --> emitido: POST tickets (servidor descuenta ledger)
  emitido --> activado: cliente presenta ticket y pide llave de activos
  emitido --> expirado: TTL 6 h sin activar (se devuelve la unidad)
  activado --> completado: cliente informa fin; servidor valida huella de ensamblado
  activado --> anulado: fallo del sistema reportado y verificable (maximo 2 por dia)
  activado --> expirado: TTL 12 h sin cierre (cuenta como usado)
  completado --> [*]
  anulado --> [*]
  expirado --> [*]
```

Notas: (a) reclamar «fallo» manualmente no devuelve el uso salvo diagnóstico verificable (firma del módulo de captura/ensamblado con el `ticket_id`); tope de 2 anulaciones por día. (b) Un ticket expirado tras activarse cuenta como usado: el contenido ya se descifró. (c) Cada regeneración usa un ticket `regen` ligado al de video. (d) Endpoints: `POST /v1/tickets`, `POST /v1/tickets/{tid}/activar` y `POST /v1/tickets/{tid}/completar`. (e) Los TTL de 6 h y 12 h están en discusión `[CA-4]`; el momento de emitir el ticket del proyecto, en `[CA-1]`.

---

## 8. Referidos

### 8.1 Reglas del dueño (literales)

- Un código por cuenta.
- (a) Dueño **no premium**: quien canjea su código recibe **2 videos extra**; el dueño recibe **1 día gratis de premium, a elegir el día en que lo canjea**.
- (b) Dueño **premium**: su código da **3 días de premium al invitado**.
- Recompensa del premium referente: **cupón de 30 %** en su siguiente mes cuando **5 personas** hayan usado su código; **sube a 40 %** si alguno de esos 5 después se suscribe.
- Los códigos no se acumulan: cada cuenta canjea **un solo código del mismo tipo, una sola vez en la vida**.

### 8.2 Interpretaciones [D] y alternativa estricta

| Ambigüedad | Interpretación elegida | Alternativa |
|---|---|---|
| «Ese tipo de code» | Dos tipos: **premium-code (P)** y **free-code (F)**; el tipo lo fija el estado premium del dueño **al instante del canje**. Una cuenta canjea como máximo 1 P y 1 F en su vida. | **Estricta:** un solo código en la vida sin importar el tipo (`regla_canje = uno_total`). Menos farmeo, menos atractivo. Interruptor de configuración (S5). |
| «Videos extra» a quién | Al **invitado** (empuja a probar, no premia al dueño por volumen). | Al dueño (más farmeable): descartada (S6, Q5). |
| «Elegir el día» | El dueño recibe un **pase de día**: activa cuando quiera un día calendario premium (día de cuota local) dentro de 90 días; máximo 2 pases en inventario y 12 por año (S7). | Día fijo automático: peor experiencia. |
| «Después se suscribe» | Alguno de los 5 realiza un **primer cobro de suscripción exitoso, no reembolsado ni disputado a los 14 días** (huella de tarjeta distinta de la del dueño). | Sin ventana: abre fraude con tarjeta propia. |
| «5 personas hayan usado su código» | Cinco canjes **elegibles** (§8.3). | Contar canjes brutos: más fraude. |
| Cuándo se puede canjear | Hasta **14 días** tras crear la cuenta del invitado (S8) y solo con correo verificado. | Sin límite: cuentas antiguas cosechan días. |
| Invitado ya premium | No puede canjear un P (no obtiene valor); sí un F. Se informa con claridad. | Sumar días: complica el motor. |
| Dueño que deja de ser premium | El código pasa a tipo F para canjes futuros; los ya canjeados conservan su recompensa. | |

### 8.3 Canje «elegible» y anti-farmeo

Un canje se registra de inmediato (el invitado recibe su recompensa al instante) pero **cuenta para el dueño solo cuando se cumplen**: correo del invitado verificado; **24 h** de antigüedad; **≥ 1 video completado** por ticket (prueba de uso real); sin coincidencia de dispositivo ni de huella de tarjeta con el dueño; no más de **2 canjes elegibles por dueño desde el mismo hash de IP en 7 días** (S18). Topes: el dueño premium gana **máximo 4 cupones al año** (S21); el dueño no premium, **máximo 2 pases en inventario y 12 al año**; un solo código activo por cuenta (rotación del código solo vía soporte). El código es una cadena de 10 caracteres base32 Crockford con dígito de control; el endpoint de canje limita a 5 intentos por hora por cuenta y 20 por hash de IP/día.

### 8.4 Estados del canje y del cupón

```mermaid
stateDiagram-v2
  [*] --> registrado: invitado canjea (recompensa al invitado)
  registrado --> elegible: correo verificado + 24 h + 1 video + sin coincidencias
  registrado --> rechazado: coincidencia de dispositivo o tarjeta
  elegible --> contado: suma al ciclo del dueno
  contado --> [*]
  rechazado --> [*]
```

### 8.5 Ciclo del referido premium con cupón

```mermaid
flowchart TD
  A["Dueno premium comparte su codigo"] --> B["Invitado canjea P: 3 dias premium"]
  B --> C{"Canje elegible?"}
  C -->|"no"| X["No cuenta para el ciclo"]
  C -->|"si"| D["Ciclo del dueno: n de 5"]
  D --> E{"n llega a 5?"}
  E -->|"no"| D
  E -->|"si"| F["Crear recompensa cupon_30 pendiente"]
  F --> G{"Alguno de los 5 se suscribio y supero 14 dias sin devolucion?"}
  G -->|"si, antes de aplicar"| H["Subir a cupon_40"]
  G -->|"no"| I["Mantener cupon_30"]
  H --> J["Proxima factura: descuento unico en Stripe"]
  I --> J
  J --> K{"Aplicado antes de 90 dias?"}
  K -->|"si"| L["Recompensa usada; abrir nuevo ciclo"]
  K -->|"no"| M["Caduca; nuevo ciclo"]
```

Detalles [D]: el cupón se aplica **a la siguiente factura** como descuento de un solo uso (Stripe: cupón `percent_off` 30 o 40, `duration=once`, un solo descuento por suscripción; nunca se apilan 30 y 40 ni con otro cupón). **Si el referente tiene plan anual**, la recompensa se expresa como saldo a favor equivalente a 30/40 % de un mes mensual (USD 0.60 / 0.80) para no regalar el 30 % del año (USD 4.50). La mejora a 40 % es posible hasta 3 días antes de generar la factura; no es retroactiva a facturas ya emitidas. Si el dueño cancela, el cupón caduca a los 90 días.

### 8.6 Escenarios Given/When/Then

| # | Dado | Cuando | Entonces |
|---|---|---|---|
| R1 | Ana (gratis) tiene el código `K7M2…`; Beto se registró hace 2 días y verificó su correo | Beto canjea el código | Canje tipo F; Beto recibe **+2 videos extra** (caducan en 30 días); Ana recibe **1 pase de día**; el canje cuenta para Ana solo tras 24 h y 1 video completado de Beto |
| R2 | Carla (premium) con código; Dani sin premium | Dani canjea | Tipo P; Dani tiene **3 días premium** desde ahora (esfuerzo `high`, sin tope diario local) |
| R3 | Dani ya canjeó un P | Dani canjea otro P | Rechazo: «ya usaste un código de este tipo» (nunca en la vida) |
| R4 | Dani ya canjeó un P y nunca un F | Dani canjea un F de una cuenta gratis | Permitido (regla D7); con regla estricta se rechaza |
| R5 | Carla premium con 4 elegibles | Un quinto invitado se vuelve elegible | Se crea `cupon_30` pendiente |
| R6 | `cupon_30` pendiente y 8 días después un invitado paga su primera suscripción | Pasan 14 días sin devolución y faltan 3+ días para la factura de Carla | Sube a `cupon_40`; la siguiente factura mensual (1.99) cobra 1.19 |
| R7 | El invitado pagó con la misma huella de tarjeta que Carla | Se evalúa la mejora | No sube a 40 %; el canje queda marcado y va a revisión |
| R8 | Ana (gratis) activó su pase para el día 20 | Llegan las 00:00 del día 21 (zona de su cuenta) | Se desactiva; vuelve a 4 videos/día |
| R9 | Ana generó 4 videos hoy | Pide el quinto por MCP | Servidor niega el ticket (`cuota_diaria_agotada`); el MCP devuelve un mensaje legible; no se ejecuta nada |
| R10 | Ana gratis pide `high` | Cualquier modo | Ticket negado (`esfuerzo_no_permitido`); sugerir Premium |
| R11 | Premium cancela el día 10 (periodo hasta el 28) | Día 12 | Sigue premium hasta el 28; luego gratis; el estado `cancela_al_final = true` es informativo |
| R12 | Cobro rechazado en renovación | Llega `invoice.payment_failed` | `past_due` con gracia de 3 días; después, gratis; Stripe reintenta según su configuración |
| R13 | Disputa recibida | Llega `charge.dispute.created` | Premium suspendido de inmediato, recompensas del canje relacionado congeladas, bandera de riesgo |

---

## 9. Protección del cliente local y del MCP

### 9.1 Principio y alcance honesto

Un binario que corre en la máquina del usuario **no puede protegerse del todo**: se puede desensamblar, depurar, parchear, volcar su memoria y falsear su entorno. Aquí no se promete lo contrario. Objetivos: (1) **mover el valor al servidor** para que parchear el binario no regale lo importante; (2) **elevar el costo** de la elusión por encima de USD 1.99 al mes para casi todos; (3) **detectar y limitar** abuso (cuentas, dispositivos, patrones); (4) que el MCP no pueda gastar cuota por sí solo. Quién queda fuera: un atacante dedicado que invierta días de ingeniería inversa; asumimos esa pérdida.

### 9.2 Qué se puede y qué no

| Se puede (razonable) | No se puede |
|---|---|
| Que ninguna cuota ni vigencia dependa de un archivo local | Impedir que un humano inspeccione o parchee el binario |
| Firmas Ed25519 verificables sin secretos locales | Ocultar secretos que el cliente necesita para descifrar (la llave existe en memoria un instante) |
| Tickets de un solo uso y ledger autoritativo | Evitar que un usuario pague una vez y comparta resultados descifrados |
| Cifrar activos con llaves entregadas por ticket y marcarlas con huellas por ticket | Garantizar que un volcado de memoria no revele los activos |
| Vincular licencias a clave de dispositivo | Impedir que un usuario use varias cuentas (sin guardar IP) |
| Detectar y revocar con pistas estadísticas | Eliminar la piratería; solo encarecerla |

### 9.3 Licencia / derecho firmado [D]

Formato compacto `FRL1` (cabecera, carga útil JSON canónico, firma Ed25519), análogo a un JWT sin algoritmos negociables:

| Claim | Contenido |
|---|---|
| `ver` | Versión del formato (1) |
| `iss` | `ferimenty-cloud` |
| `sub` | `usuario_id` opaco (no el correo) |
| `jti` | Id de licencia (revocable) |
| `kid` | Identificador de llave de firma |
| `cnf` | Huella SHA-256 de la clave pública del dispositivo (vinculación) |
| `plan` | `gratis`/`premium` |
| `esfuerzo_max` | `medium`/`high` |
| `premium_hasta` | Instante UTC o nulo |
| `tope_dia` | 4 / nulo |
| `regen_por_video` | 6 / 100 |
| `zona` | IANA |
| `iat`, `exp` | `exp = iat + 48 h` |
| `bundle_min` | Versión mínima de activos cifrados exigida (rotación) |
| `rev_epoch` | Versión de la lista de revocación que el cliente debe tener (LIC-13) |
| `min_version` | Versión mínima del binario; `blocked_builds` viaja en la lista de revocación (RE-18) |

Reglas: la licencia **no concede nada por sí sola**: sirve para pintar la UI y para validar sin red que no se alteró. La autoridad es el ticket. Se renueva en silencio al arrancar y cada 12 h con conexión. Llaves: llave raíz Ed25519 **fuera de línea** (la custodia el dueño), que firma un conjunto de llaves de servicio (`kid`); el binario incluye la llave raíz y acepta conjuntos firmados. Rotación de la llave de servicio cada 90 días con solapamiento de 30; revocación por lista (`jti`, `dispositivo`) descargada con la licencia. Compromiso de la llave de servicio: se emite un conjunto nuevo firmado con la raíz y se sube `bundle_min`. Cada respuesta de Cloud (licencia, ticket, llave, lista de revocación, error de cuota) va **firmada con Ed25519 además de TLS** y lleva `hora_servidor` (LIC-06, LIC-08): un MITM con una CA instalada no puede falsificarla. El binario lleva solo claves públicas (la actual y la siguiente, por `kid`) y verifica con `verify_strict` (LIC-01). La clave de **actualizaciones** es distinta de la de licencias (RE-16). Custodia de la raíz: Q12.

### 9.4 Tickets de video [D]

`FTK1` = firma Ed25519 sobre `{tid, sub, did, tipo, esfuerzo, modo, proyecto_ref (hash opaco), emitido, exp, nonce, idx_ledger}`. Emisión: `POST /v1/tickets` con prueba de posesión del dispositivo (firma de la petición con la clave del dispositivo, marca de tiempo y `nonce`; ventana ±2 min; anti-replay por `nonce` en memoria con TTL), `client_request_id` para idempotencia, y transacción atómica en servidor. Un ticket vale para **un proyecto/video**; no se transfiere a otro dispositivo (`did`). En web, el `back` solicita el ticket a Cloud por mTLS en nombre del usuario autenticado. Endpoints: `POST /v1/tickets` (emitir), `POST /v1/tickets/{tid}/activar` (entrega la llave de contenido sellada al dispositivo) y `POST /v1/tickets/{tid}/completar` (huella de ensamblado). La petición añade `build_id` y `flags` (banderas RE-17, §9.11), que no entran en la firma del ticket. Caducidades: §7.4 `[CA-4]`; momento de emisión dentro del pipeline: `[CA-1]`.

### 9.5 Activos críticos cifrados [D]

Los **prompts, playbook de escenas, plantillas y presets** (el valor que 11 §12 reconoce en el playbook) **no viajan en claro en el binario**: van en un *bundle* cifrado (AES-256-GCM, versionado `bundle_vN`). La llave de contenido se entrega **solo** al activar un ticket válido, envuelta para la clave pública X25519 del dispositivo (sealed box), con TTL de uso de una sesión de generación. Por esfuerzo, hay sub-bundles (`high` solo con ticket `high`). El motor (validadores, renderizador, ffmpeg) sí está en el binario: sin los activos no produce escenas útiles. Mitigaciones adicionales: marcas de agua determinísticas por ticket en textos de plantilla (rastreo de fugas); rotación mensual de bundles con `bundle_min` (un volcado queda obsoleto); fragmentos por etapa con llaves separadas. **Limitación reconocida:** quien pague una vez puede volcar los activos descifrados de memoria; la defensa es la rotación y la marca de agua, no la imposibilidad.

**Clasificación honesta de activos (doc 19 §2.3, MCP-15):** el LLM del usuario necesita *leer* parte del playbook, y eso no puede ser secreto frente al dueño del cliente MCP.

| Clase | Contenido | Tratamiento |
|---|---|---|
| **P0** (expuesto al LLM) | Índice, esquemas, anti-patrones, fichas de plantilla (slots y límites), prompts MCP | Copiable por diseño. Se sirve solo con licencia válida, con tope de volumen y marca de agua (MCP-14, RE-10) |
| **P1** (interno) | HTML/CSS de plantillas, tokens de estilo, símbolos/SVG, prompts internos, autofix | Va en `bundle_vN` cifrado (AES-256-GCM, RE-09); ninguna herramienta MCP lo devuelve |
| **P1-premium** | Prompts y parámetros de `high` | Sub-bundle con otra llave, solo con ticket de `esfuerzo = high` (`bundles_activos.esfuerzo_min`, LIC-11) |

Los datos del usuario nunca entran en el paquete ni se cifran con claves de licencia: revocar una licencia no secuestra proyectos (RE-20). Tarea previa de C4a: clasificar cada recurso hoy servido por MCP.

### 9.6 Ledger y servidor autoritativo

El ledger append-only (`ledger_uso`) es la verdad. Reglas: `idem` único por usuario; el contador diario sólo sube con condición atómica; un auditor offline recalcula contadores desde el ledger para detectar deriva; ajustes manuales quedan como asientos `ajuste` con motivo y autor (06 ADM-09).

### 9.7 Modo sin conexión con gracia limitada

La `FRL1` dura **48 h** y se renueva en silencio (al arrancar y cada 12 h con conexión). La **gracia sin conexión es de 72 h desde el último `iat`** (LIC-07, MCP-22): dentro de ella se puede abrir, editar, consultar y exportar lo ya generado. Para generar sin red, Cloud puede entregar un **lote de tickets prefirmados** (premium: hasta 6; gratis: hasta 2), ya descontados del ledger al emitirlos, válidos 72 h y usables sin red; los no usados se devuelven al expirar. `[CA-2]`: entregar con el lote las llaves de contenido (necesarias para descifrar P1 sin red) no se implementa hasta que el dueño decida. Sin renovación en **72 h**: no se genera. La gracia no amplía derechos: solo evita cortar el trabajo en curso. **El tiempo local no autoriza nada**: cada respuesta lleva `hora_servidor`; el cliente guarda el ancla `(hora_servidor, reloj monótono)` y el máximo reloj de pared visto; un retroceso de más de 5 min o un salto sospechoso exige renovar en línea y levanta la bandera `clock_tamper` (LIC-08). Sin red, la UI y el MCP muestran el modo «lectura + edición»; nunca se falla abierto ni se borran datos.

### 9.8 Riesgo propio del MCP

El LLM conectado por MCP es un cliente **no confiable** (11 §7.1) que ahora además puede **gastar cuota**. Decisiones [D]:

1. El LLM **nunca** posee la clave de dispositivo ni la licencia: solo llama herramientas; el proceso Ferimenty firma.
2. Herramientas que consumen cuota (`run_all`, inicio de video, regeneración) usan el patrón **propuesta + confirmación** de 11 §7.3. La **primera `run_all` de cada proyecto** y toda acción destructiva exigen **confirmación fuera de banda** (código de un solo uso que el LLM no ve; MCP-09); la clase D no tiene modo automático. Solo después un premium puede activar la confirmación automática de las herramientas costosas, con tope de 3 tickets por hora por sesión MCP.
3. Idempotencia por `client_request_id` y `expected_version` (LOC-08): un reintento del LLM no cobra dos veces.
4. Mensajes de error al LLM breves y sin datos de licencia, llaves ni rutas (evita inyección y fuga).
5. Límite de llamadas por minuto (LOC-06) más límite de tickets por hora por dispositivo en servidor.
6. Un contenido hostil leído por el LLM no puede aumentar los topes: viven en el servidor.
7. Las 24 herramientas se clasifican en R/W/C/D/E (doc 19 §5.1). El token HTTP lleva ámbitos `read`, `write`, `cost` y caduca (MCP-02, MCP-05); en **stdio** el ámbito se fija al lanzar con `--scope` (MCP-25).
8. HTTP solo con TLS, `Host`/`Origin` estrictos y límite de conexiones (MCP-03, MCP-04, MCP-24); stdio por defecto (Q16).
9. El playbook P0 se sirve solo con licencia válida y con tope de volumen; el P1 nunca sale por MCP (MCP-14, MCP-15).
10. Todo texto del proyecto es dato no confiable en campos de datos, con resúmenes fijos (MCP-12, MCP-18); catálogo de herramientas fijado con `catalog_hash` (MCP-21); auditoría encadenada por hash (MCP-20); sin ruta absoluta ni secretos en respuestas (MCP-13, MCP-16).
11. Hallazgo H-6 del doc 19: `delete_project` hoy borra sin confirmación; se corrige en C4a antes que cualquier otra cosa.

Detalle de amenazas, pruebas ofensivas y pipeline de build: [doc 19](19-antiingenieria-inversa-y-mcp.md), tareas C4a y C4b. Las skills de seguridad ya se aplicaron a mano a ese plan (19 §13).

### 9.9 Cómo se aplican los límites en la web

Autoridad total en servidor: el front web no tiene licencia ni activos; cada acción pasa por la sesión del usuario → `back` → Cloud (ticket por mTLS). Los activos viven solo en el VPS de IA. Las cuotas, el esfuerzo y los créditos se aplican igual que en 7.1 sin posibilidad de parche en el cliente.

### 9.10 Dispositivos y cuentas compartidas

Máximo **2 dispositivos activos en gratis y 3 en premium** (S9; `dispositivos`), con espera de 7 días para cambiar uno (LIC-09). La clave de dispositivo se crea en la app, se guarda en el almacén del SO (Keychain, Credential Manager o archivo cifrado 0600; LIC-02) y no es exportable cuando el SO lo permite. **No se usa huella de hardware** en el MVP. Señales de abuso sin IP persistente (LIC-12): dispositivos por licencia, tasa de tickets, ratio de tickets activados frente a completados, banderas RE-17 y uso simultáneo; una licencia compartida por muchos equipos se marca para revisión.

### 9.11 Integridad, telemetría, revocación y actualizaciones

- **Revocación (LIC-13):** lista firmada de `jti`, `did`, `kid` y builds con `rev_epoch`, descargada con cada renovación de la licencia y cada ticket; `min_version` y `blocked_builds` fuerzan la actualización (RE-18). Revocar detiene la emisión de tickets y la entrega de llaves; no bloquea el acceso del usuario a sus proyectos.
- **Integridad (RE-13, RE-14):** el cliente verifica su firma de código, el hash del paquete P1 y los de ffmpeg/Chromium. El resultado no se muestra como «manipulado»: se convierte en bandera para Cloud y, si se repite, en degradación no obvia sin tocar datos del usuario. No hay un `if licensed` central: la dependencia real es descifrar P1.
- **Telemetría mínima (RE-17, D15):** máscara de bits (`sig_invalid`, `pack_hash_mismatch`, `debugger_seen`, `dyld_env`, `clock_tamper`, `unsigned_build`), `build_id` y versión, solo dentro de las peticiones de ticket y licencia; sin IP, rutas, procesos ni contenido. Se documenta en la política de privacidad (interés legítimo) y requiere la aprobación de **Q9**.
- **Actualizaciones (RE-16):** manifiesto firmado con la clave de actualizaciones (`version`, `sha256`, `tamaño`, `fecha_expira`, `min_supported`), con frescura y anti-rollback.
- **Rotación (LIC-14):** firma en línea cada 90 días con solape de 30; paquete P1 con rotación mensual; un `kid` desconocido fuerza renovación.

### 9.12 Build, firma y release

Detalle en [19 §7 y §8](19-antiingenieria-inversa-y-mcp.md). Resumen: perfil `release-dist` y rutas remapeadas (RE-01, RE-02); `--locked`, `cargo deny` y `cargo audit` (RE-30, RE-31); SBOM y atestación de procedencia (RE-33, RE-35); secretos de firma fuera del repo y raíz offline (RE-36); firma Developer ID, hardened runtime, entitlements vacíos y notarización en macOS (RE-07, RE-08), lo que exige la cuenta Apple Developer de **99 USD al año** (**Q13**); Windows y Linux después (RE-19, **Q14**). Aún no se ofuscan flujos ni se usa `PT_DENY_ATTACH` (RE-05, RE-12): disparadores en 19 §10.

### 9.13 Mapa de controles del doc 19 en este plan

| Controles del doc 19 | Decisión / sección aquí | Tarea |
|---|---|---|
| LIC-01, LIC-06, LIC-14 | Claves públicas, respuestas firmadas, rotación (§9.3, §9.11) | C1, C4b |
| LIC-02, LIC-03 | Almacén seguro y `EntitlementGate` único (§4.2, §9.8, §9.10) | C4b, C5 |
| LIC-04, LIC-05 | Ticket de un solo uso y ledger (§7.4, §9.4, §9.6) | C1, C2, CA-3 |
| LIC-07, LIC-08, MCP-22 | Gracia de 72 h y tiempo del servidor (§9.7) | C5 |
| LIC-09, LIC-12 | Dispositivos y señales (§9.10, §10.1) | X1, C2 |
| LIC-10 | Referidos sin fraude (§8.3) | C3 |
| LIC-11 | Derechos por funcionalidad (§7.1 Q-03, §9.5) | C2, C4b |
| LIC-13, RE-18 | Revocación y versiones mínimas (§9.11) | C1, X3 |
| LIC-15 | Baja por fraude sin reembolso (Q8) | X4 |
| RE-01..RE-06 | Compilación endurecida (§9.12) | C4a |
| RE-07, RE-08, RE-19 | Firma y notarización (§9.12) | C4b |
| RE-09, RE-10, RE-14, RE-20 | Paquete cifrado y marca de agua (§9.5) | C4b |
| RE-11, RE-12, RE-13, RE-15, RE-17 | Integridad y telemetría (§9.11) | C4b |
| RE-16 | Actualizaciones firmadas (§9.11) | C4b, X3 |
| RE-30..RE-39 | Build y release (§9.12) | C4a (MVP), C4b |
| MCP-01, MCP-10, MCP-21 | Catálogo cerrado y anotaciones (§9.8) | C4a |
| MCP-02..MCP-05, MCP-24, MCP-25 | Token, TLS, Host/Origin, ámbitos (§9.8) | C4a |
| MCP-06 | Gate con ticket para herramientas C (§9.8) | C5 |
| MCP-07, MCP-08, MCP-11, MCP-13, MCP-17 | Límites, entradas y rutas (§9.8) | C4a |
| MCP-09 | Confirmación fuera de banda (§9.8) | C4a |
| MCP-12, MCP-16, MCP-18, MCP-20 | Datos no confiables, anti-exfiltración, auditoría (§9.8) | C4a |
| MCP-14, MCP-15 | Playbook P0/P1 (§9.5) | C4a, C4b |
| MCP-19, MCP-23 | `doctor` e idempotencia durable (§9.8) | C4a, C4b |
| P-01..P-22 | Pruebas ofensivas (§14) | C4b, X5 |

---

## 10. Seguridad del login y del servidor

Se apoya en 06 (AUT-01..13, ADM-01..12, PRX-04/05, CUO-02, IPC) y 05 (usuarios, credenciales, sesiones, tokens). Este plan no cambia el login de 06 (contraseña Argon2id + código de 8 dígitos por correo, A2F para todos); añade protección anti-fraude y la integración con licencias.

### 10.1 Reconciliación con «solo correo y usuario, sin guardar IP» [D, requiere aprobación — Q9]

05 §10 y 06 PRX-05 prohíben persistir IP; pero limitar tasas, bloquear IPs y frenar el farmeo de referidos exige alguna señal. Esquema de **mínimos**:

| Elemento | Decisión |
|---|---|
| Qué se guarda | `h = HMAC-SHA-256(sal_rotativa, IP truncada)` (IPv4 /32, IPv6 /56). Nunca la IP en claro en BD de negocio. |
| Sal | Clave de servidor que **rota cada 24 h** (se conserva la del día anterior 24 h más para ventanas deslizantes). Para el contador de **referidos** se usa una sal con rotación **semanal** (TTL 7 días) porque el farmeo se reparte en días. |
| Dónde | **Memoria** del proceso y, si hay varias instancias, colección `senales_tmp` con TTL (24 h / 7 d). Cero relación de largo plazo con la cuenta. |
| Qué se asocia | Contadores por `(h, evento)` y, solo en la ventana del bloqueo, pares `(cuenta, h)` para AUT-07. No se perfila ni se enlaza entre días (la rotación lo impide). |
| Qué no se hace | Ni geolocalización, ni huella pasiva del navegador, ni venta o cesión. |
| Logs del proxy | Rotados ≤ 14 días y anonimizados (05 §10, ya vigente). |
| Cambio de política | La política de privacidad debe citar: IP tratada de forma efímera con hash para seguridad; base legítima: interés legítimo (seguridad y antifraude). Hasheada sigue siendo dato personal a efectos del RGPD [PREVIO]; X4 lo redacta, el abogado lo valida. |
| Banderas de manipulación (RE-17) | Máscara de bits dentro de las peticiones de ticket y licencia, ligada al `jti` opaco; sin IP, rutas ni procesos. Requiere Q9 y mención en la política de privacidad |
| Huella de dispositivo propia | La clave pública del dispositivo es creada por la app y no es un identificador de hardware; se revoca con la cuenta. |
| Huella de tarjeta | Se guarda `HMAC(card.fingerprint de Stripe)`, solo para detectar autoreferidos; sin datos de tarjeta. |

### 10.2 Límites, backoff, bloqueo y CAPTCHA (valores iniciales, calibrables)

| Evento | Límite por IP (hash) | Límite por cuenta | Reacción |
|---|---|---|---|
| Login paso 1 | 10 intentos / 15 min | 5 fallos / 15 min | Backoff `2^n` s (1, 2, 4… máx. 15 min) por cuenta; respuesta idéntica siempre (AUT-06) |
| CAPTCHA | Desde 3 fallos por par (cuenta, IP) o 10 por IP en 15 min | | Turnstile; si la privacidad lo impide, ALTCHA (prueba de trabajo, sin cookies) |
| Bloqueo temporal de IP | 30 fallos / hora → bloqueo 1 h; reincidencia → 24 h (tope; nunca permanente) | | 429 con `Retry-After`; la víctima puede entrar desde otra red tras A2F |
| A2F paso 2 | 20 / hora | 5 intentos por desafío (AUT-09) | Invalida el desafío |
| Reenvío de código | | 60 s entre envíos, 5/hora | |
| Registro | 5 / día por hash (CAPTCHA siempre desde el 3.º) | | Correos desechables bloqueados (CUO-02) |
| Recuperación de contraseña | 10 / hora | 3 / hora | Respuesta uniforme |
| Canje de código | 20 / día | 5 / hora | Mensaje neutro ante inexistente o ya usado |
| Tickets | 120 / hora por hash | 30 / hora por dispositivo | 429 |
| Licencia (renovación) | 60 / hora | 10 / hora por dispositivo | |

Las IPs compartidas (CGNAT, escuelas) hacen que los límites por IP sean laxos y los de cuenta estrictos; **CAPTCHA antes que bloqueo** para no castigar a inocentes.

**Opciones de CAPTCHA** [Turnstile VERIFICADO developers.cloudflare.com/turnstile, 2026-11-19]: gratis, procesa «solo los datos estrictamente necesarios», recoge señales del navegador (prueba de trabajo, APIs web, comportamiento); **la página no confirma ausencia de cookies** (menciona una cookie de «pre-clearance» opcional para SPA). ALTCHA (prueba de trabajo autoalojada, sin servicio de terceros) [PREVIO, no verificado hoy]. Decisión: **Turnstile en modo gestionado, sin pre-clearance**, con ALTCHA como alternativa si el dueño no desea tercero (Q10).

### 10.3 Credential stuffing y enumeración

- Anti-enumeración: AUT-06 y ADM-02/03 (misma respuesta, mismo tiempo, hash ficticio para inexistentes, envío de correo asíncrono).
- Credential stuffing: contraseñas filtradas rechazadas (AUT-02, k-anonimato); señal global: ratio de fallos > 5× la línea base de 1 h o muchos usuarios distintos desde pocos hashes → modo «bajo ataque» (CAPTCHA global, límites a la mitad) y alerta (AUT-10).
- Respuesta de canje, referidos y licencias también uniformes para no exponer qué códigos existen.
- A2F por correo: Resend primario y respaldo (Brevo/SES) con puerto `Mailer` (10 §4). Con ~20 correos por usuario y mes (README) y el tope de 100/día de Resend gratis, el respaldo se vuelve necesario con ~50 inicios de sesión diarios.

### 10.4 Webhook de Stripe

1. Endpoint propio, solo POST, tamaño máximo pequeño, **cuerpo en bruto** para verificar la firma `Stripe-Signature` con el secreto del endpoint y tolerancia de marca de tiempo (300 s por defecto en las bibliotecas oficiales [PREVIO]).
2. Rechazo si la firma o el tiempo fallan (400, sin detalles).
3. **Idempotencia:** insertar `stripe_event_id` único en `eventos_pago` antes de procesar; reentregas devuelven 200 sin repetir.
4. **No confiar en el orden ni en el contenido del evento:** tras validar, se vuelve a consultar el objeto (suscripción/factura) a la API de Stripe y se recalculan los `derechos` (reconciliación).
5. Eventos mínimos: `checkout.session.completed`, `customer.subscription.created|updated|deleted`, `invoice.paid`, `invoice.payment_failed`, `charge.refunded`, `charge.dispute.created|closed`.
6. Responder 2xx rápido; trabajo pesado asíncrono; reintentos de Stripe tolerados; una tarea periódica reconcilia suscripciones activas contra Stripe cada noche.
7. Claves restringidas (Restricted API Key) con permisos mínimos; secretos en el gestor del VPS (06 SEC).

### 10.5 Flujo: webhook → derechos

```mermaid
sequenceDiagram
  participant S as Stripe
  participant W as Endpoint webhook
  participant DB as Mongo Cloud
  participant D as Calculo de derechos
  S->>W: POST evento firmado
  W->>W: verificar firma y tolerancia
  W->>DB: insertar stripe_event_id (unico)
  alt ya existe
    W-->>S: 200 sin accion
  else nuevo
    W->>S: consultar suscripcion/factura actual
    W->>DB: actualizar suscripciones
    W->>D: recalcular derechos (union de fuentes)
    D->>DB: guardar derechos v+1
    W-->>S: 200
  end
  Note over DB: la proxima licencia/ticket lee derechos v+1
```

### 10.6 Estados de la suscripción y efecto en los derechos

| Estado Stripe / interno | ¿Premium? | Detalle |
|---|---|---|
| Sin suscripción | No | Gratis |
| `incomplete` | No | Pago no completado |
| `active` | Sí | |
| `active` con `cancel_at_period_end` | Sí hasta `periodo_fin` | |
| `past_due` | Sí hasta `gracia_hasta` (3 días) | Luego no |
| `unpaid` / `canceled` | No | |
| Reembolsada | No desde la fecha del reembolso | Política de X4 |
| Disputada | No de inmediato | Reevaluar al cerrarse la disputa |
| Días de regalo / pase de día | Sí mientras dure | Por unión (Q-05) |

### 10.7 Qué se monitorea (alertas a canal interno, 06 LOG-04)

Picos de 401/429; ratio de fallos de login y de A2F; fallos de verificación de firma de webhook; eventos Stripe sin procesar > 5 min; desajuste entre Stripe y `suscripciones` (reconciliación nocturna); canjes por hash/día; cuentas con más dispositivos de los permitidos o tickets inusuales; banderas RE-17 repetidas por 1000 licencias; intentos de reutilizar un `tid`; lecturas masivas de recursos MCP; tickets `expirado` tras activar (abuso); desviaciones del ledger; devoluciones/disputas por día; tasa de nuevos registros y de conversión; uso de créditos web frente a capacidad; salud del backup (< 26 h); caducidad de certificados; rotación de llaves próxima; cuota de correo (Resend 100/día).

---

## 11. Flujo principal: alta → canje → ticket → generación

```mermaid
sequenceDiagram
  actor U as Usuario
  participant A as App local o web
  participant C as Ferimenty Cloud
  participant L as LLM (local, MCP o web)
  U->>A: Registro (correo, usuario, contrasena, zona)
  A->>C: POST /auth/registro (+CAPTCHA si aplica)
  C-->>A: correo de verificacion
  U->>A: Verifica correo y entra (codigo A2F)
  A->>C: login paso 1 y 2
  C-->>A: sesion + registro de clave de dispositivo
  A->>C: POST /referidos/canjear {codigo}
  C->>C: valida reglas (tipo, una vez, ventana 14 dias)
  C-->>A: recompensa (videos extra o dias premium)
  A->>C: GET /licencia (firma de dispositivo)
  C-->>A: licencia FRL1 (48 h)
  U->>A: Crear video (esfuerzo medium)
  A->>C: POST /tickets {tipo, esfuerzo, client_request_id}
  C->>C: descuento atomico en ledger y cuota del dia
  alt hay cuota
    C-->>A: ticket FTK1
    A->>C: activar ticket (pide llave de activos)
    C-->>A: llave envuelta para el dispositivo
    A->>L: prompts y playbook descifrados en memoria
    L-->>A: guion, escenas
    A->>C: completar ticket (huella de ensamblado)
    C->>C: ledger: completado
  else sin cuota
    C-->>A: cuota_diaria_agotada
    A-->>U: mensaje claro con proximo reinicio
  end
```

---

## 12. Reparto y orden

### 12.1 Principios

Reparto fijo del dueño («tú eliges la mitad y Codex la otra»), ejecutado en paralelo. No se encontró dependencia circular, así que **no se ajusta el reparto**. La unión entre ambos lados es el **contrato C1** (formatos y API) y puertos Rust: `ferimenty-cloud-contract` (tipos y esquemas), `ferimenty-entitlements` (C2) y `ferimenty-referrals` (C3) como crates de dominio puro, que X1 consume desde el servicio. Los nombres de crates son propuestas.

Esfuerzo (puntos: S=1, M=2-3, L=4, XL=6): **Claude 20** (C1=4, C2=3, C3=3, C4=6 [C4a=2, C4b=4], C5=4), **Codex 19** (X1=6, X2=4, X3=3, X4=5, X5=1). Equilibrio ≈ 51/49. Las tareas del doc 19 ya estaban contadas en C4; el hueco de los endpoints de Cloud (`[CA-3]`) añadiría 2 puntos a quien se decida.

### 12.2 Tabla

| Tarea | Dueño | Entregables | Posee (archivos/áreas) | Criterio de salida verificable | Depende de | ¿Puede empezar ya? |
|---|---|---|---|---|---|---|
| **C1** Contrato de derechos y tickets + modelo de datos Mongo | Claude (orquesta agentes) | Especificación de `FRL1`, `FTK1`, API app↔Cloud (OpenAPI), claves y rotación; colecciones, índices, TTL y `$jsonSchema` de §5.4; semillas de pruebas | `docs/contratos/CLOUD-*.md`, `crates/ferimenty-cloud-contract/` (propuesto) | Esquemas validan con ejemplos buenos y malos; pruebas de firma/verificación Ed25519 con vectores; revisión cruzada de Codex (X5) sin hallazgos críticos | Ninguna | **Sí (primero)** |
| **C2** Motor de cuotas (dominio puro) | Claude | Crate `ferimenty-entitlements`: reglas Q-01..Q-09, día por zona con reloj inyectado, esfuerzo, créditos | `crates/ferimenty-entitlements/` | Pruebas de propiedades (p. ej. con `proptest`): nunca > 4 gratis/día; día y DST correctos; unión de fuentes; idempotencia; `high` imposible en gratis; cobertura de los ejemplos R1-R13 | Tipos de C1 (puede usar tipos propios al inicio) | **Sí** |
| **C3** Motor de referidos (dominio puro) | Claude | Crate `ferimenty-referrals`: tipos P/F, canje, elegibilidad, ciclos, cupón 30/40, pases, topes, antifraude | `crates/ferimenty-referrals/` | Pruebas de propiedades: un canje por tipo en la vida; topes anuales; nunca 30+40 apilados; cupón anual como saldo; R1-R13 | Tipos de C1 | **Sí** |
| **C4a** Anti-ingeniería inversa del cliente y MCP, sin servidor (F0 del doc 19) | Claude | Perfil `release-dist` y rutas remapeadas (RE-01, RE-02); `cargo deny` y `cargo audit` (RE-30, RE-31); confirmación fuera de banda, catálogo fijo y anotaciones del MCP (MCP-09, MCP-01, MCP-10, MCP-21); ámbitos, también en stdio (MCP-05, MCP-25); topes y texto fijo (MCP-07, MCP-08, MCP-12, MCP-18); clasificación P0/P1 (MCP-15) | `crates/ferimenty-adapter-mcp/`, `Cargo.toml` (perfiles), `deploy/`, `scripts/` de build | `delete_project` no borra sin aprobación; `--scope read` rechaza `assemble_video`; `strings` sin rutas del usuario; `tools/list` igual al catálogo | Ninguna (las skills ya se aplicaron, 19 §13) | **Sí**
| **C4b** Anti-ingeniería inversa: gate, paquete cifrado y release (F1 del doc 19) | Claude | `EntitlementGate` en `ferimenty-app` (LIC-03); paquete P1 cifrado y llaves por ticket (RE-09, LIC-11); verificación de licencia y respuestas firmadas (LIC-01, LIC-06); integridad y banderas (RE-13, RE-17); firma y notarización macOS (RE-07, RE-08); canal de actualización (RE-16); SBOM y atestación (RE-33, RE-35); pruebas ofensivas P-01..P-22 | `crates/ferimenty-app/` (gate), `crates/ferimenty-playbook/`, `deploy/`, `scripts/` | Informe de pruebas ofensivas y criterio de salida F1 del doc 19 §10; parchear el contador local no produce videos; ticket repetido falla | C1 (formatos y llaves), Q13 | No: tras C1
| **C5** Integración en el cliente local | Claude | Cliente de tickets y licencias (almacén seguro LIC-02, renovación, `hora_servidor`, gracia de 72 h, lote prefirmado), mensajes de límite en front y MCP, integración con el `EntitlementGate` de C4b | `crates/ferimenty-adapter-http`, `-mcp` (solo la parte de tickets), `-app`, `front/` (puntos de integración) | E2E: sin cuota el MCP devuelve error legible; sin conexión 73 h no genera y sí edita; sin red no se falla abierto | C1, C2, C4b (gate) y los endpoints de X1 (login) | No: tras C1 y X1-login
| **X1** Servicio Ferimenty Cloud de autenticación | Codex | Registro, login, A2F, sesiones, límites, bloqueo de IP, CAPTCHA, hash de IP (§10); registro de dispositivos (`dispositivos`, máx. 2 gratis / 3 premium). Los endpoints de licencias, tickets y llaves, según `[CA-3]` | `crates/ferimenty-cloud/` (propuesto) y su `deploy/` | Pasan los tests de 06 (AUT-01..12, ADM-02/03/07): respuesta uniforme, 429, bloqueo progresivo, A2F, anti-enumeración; un 3.er dispositivo gratis es rechazado | Docs 05/06; C1 para dispositivos y endpoints de licencia | **Sí** (auth); endpoints de licencia tras C1
| **X2** Integración Stripe | Codex | Checkout, Customer Portal, webhooks firmados e idempotentes, cupones 30/40, ciclo de vida, impuestos | `crates/ferimenty-cloud/` módulo pagos | Pruebas con Stripe CLI/modo prueba: firma inválida rechazada, reentrega idempotente, estados §10.6, cupón en la siguiente factura, reconciliación nocturna | **C1** (tablas `suscripciones`, `derechos`, `eventos_pago`) y Q1 | No: tras C1 |
| **X3** Despliegue y operaciones | Codex | Cloud VPS, Mongo, TLS, secretos, backups, observabilidad, alertas de fraude (§10.7) y de banderas RE-17; hospedaje del manifiesto de actualización firmado y de la lista de revocación (RE-16, LIC-13); procedimiento de custodia de la raíz (Q12) | `deploy/cloud/`, scripts de operación | Restauración de prueba, alertas disparadas, renovación TLS, restic cifrado verificado; la raíz no está en el servidor | Decisión de infraestructura (D2) | Parcial: ya (VPS/Mongo/backups); alertas tras X1/X2
| **X4** Legal/comercial + front de precios, facturación y referidos | Codex | Términos de suscripción, reembolsos (con baja por fraude demostrado sin reembolso, LIC-15), términos de referidos, privacidad (Stripe, señales, banderas RE-17), textos de precios; pantallas de precios, facturación y referidos | `docs/legal/`, `front/` (pantallas) | Borradores sin `[POR COMPLETAR]` salvo datos del dueño; pantallas con las capturas de 07 y contrato probado | Legal: ninguna. UI: contratos C1/C2/C3 | Legal **sí**; UI tras C1-C3
| **X5** Revisión crítica de este plan y del doc 19 | Codex | Informe de hallazgos por severidad | `docs/20-revision-codex-plan-suscripcion.md` (nuevo) | Cada hallazgo mapeado a decisión/supuesto aceptado o cambiado; las `CA-n` comentadas | Documentos 18 y 19 | **Sí**

### 12.3 Dependencias

```mermaid
flowchart LR
  C1["C1 contrato y datos (fundacional)"]
  C2["C2 cuotas"]
  C3["C3 referidos"]
  C4a["C4a anti-RE sin servidor"]
  C4b["C4b gate, paquete cifrado y release"]
  C5["C5 integracion cliente"]
  X1["X1 auth Cloud"]
  X2["X2 Stripe"]
  X3["X3 despliegue y ops"]
  X4L["X4 legal"]
  X4U["X4 pantallas"]
  X5["X5 revision critica"]
  X5 -.-> C1
  C1 --> X2
  C1 --> C4b
  C4b --> C5
  X5 -.-> C4b
  C1 --> C5
  C1 --> C2
  C1 --> C3
  C2 --> C5
  C2 --> X4U
  C3 --> X4U
  C1 --> X4U
  X1 --> C5
  X1 --> X3
  X2 --> X3
  X4L -.-> X2
```

Orden recomendado: **ola 1** (ya): C1, C2, C3, C4a, X1, X4-legal, X3-infra, X5. **Ola 2**: X2, C4b, X4-pantallas. **Ola 3**: C5 e integración E2E. Hito común de integración: login (X1) → licencia (C1) → ticket (C2) → pago (X2) → canje (C3) verificados de punta a punta.

---

## 13. Riesgos

| # | Riesgo | Impacto | Mitigación |
|---|---|---|---|
| 1 | Fraude de referidos (cuentas falsas, autoreferidos) | Cupones y días regalados | Elegibilidad (§8.3), topes anuales, huella de tarjeta, señales de IP, revisión manual |
| 2 | Cuentas múltiples sin guardar IP | Evadir 4/día con N cuentas | Verificación de correo, CAPTCHA, límites por hash (24 h), clave de dispositivo (máx. 2 gratis), bloqueo de dominios desechables; aceptado como pérdida residual |
| 3 | Devoluciones y disputas | A USD 1.99 una disputa de USD 15 equivale a 7.5 meses de ingreso | Reembolso fácil y pronto (X4), descriptor claro del cobro, Radar si crece, cancelación en un clic |
| 4 | Piratería del binario | Pérdida de ingreso | §9 y doc 19: valor en el servidor, paquete P1 cifrado con rotación mensual, marca de agua, revocación; precio bajo reduce el incentivo. Riesgo residual aceptado: un pagante extrae la llave y redistribuye (19 R-1) |
| 5 | Abuso del MCP (bucles, inyección) | Quema de cuota o cómputo; borrado de proyectos (hoy `delete_project` no pide confirmación) | §9.8: clases y ámbitos, confirmación fuera de banda, topes, idempotencia, texto fijo; C4a lo corrige antes del cobro |
| 6 | Costo del tope web | Pérdida por usuarios intensivos en Fase B | 40 créditos; 3 créditos/día en regalos; Fase B condicionada; mecanismo dinámico |
| 7 | Cambios fiscales | IVA/ventas digitales; registro en UE/EE. UU. | Stripe Tax sin código; restringir países; plan B MoR en anual; Q1 |
| 8 | Dependencia de Stripe y cuentas congeladas | Pérdida de cobro | Reconciliación, exportes mensuales, plan B Paddle/Polar |
| 9 | Cambio de comisiones | Margen | Revisar trimestralmente; marcas [VERIFICADO] con fecha |
| 10 | Caída de Cloud | Nadie genera | Gracia de 72 h con tickets prefirmados; Cloud pequeño y simple; alertas; backups |
| 11 | Privacidad: hash de IP | Reclamo regulatorio | Aprobación del dueño, TTL corto, política actualizada, sin perfilado |
| 12 | Menores | Pagos y edad | MVP 18+ (09), edad contractual, 13 §3 |
| 13 | Resend 100 correos/día | A2F no llega | Respaldo (Brevo/SES) o Pro |
| 14 | Pérdida de la llave raíz | Pérdida de control de firmas | Copia offline cifrada en dos lugares |
| 15 | Fuga de la llave de servicio | Licencias falsas | Rotación 90 días; revocación firmada por la raíz |
| 16 | Parche local de la comprobación | Video sin pagar | Sin ticket no hay llave de P1 (RE-09); sin `if licensed` central (RE-14); banderas y degradación (§9.11) |
| 17 | Contradicciones CA-1..CA-4 sin cerrar | Retrabajo en C1 y C5 | El dueño decide antes de que C1 congele `FTK1` y la API |

---

## 14. Checklist de verificación

- [ ] El gratis no puede obtener un 5.º ticket del día por ninguna vía (local, MCP, web), probado con reloj del dispositivo alterado.
- [ ] `high` rechazado en gratis en servidor aunque se edite la licencia local.
- [ ] Un ticket usado dos veces falla; un ticket de otro dispositivo falla.
- [ ] Sin conexión > 72 h no se genera; con conexión se renueva en silencio.
- [ ] Webhook: firma inválida rechazada; reentrega idempotente; reconciliación nocturna sin diferencias.
- [ ] Todas las respuestas de login/registro/canje son uniformes (cuerpo, código, tiempo).
- [ ] Límites 429 verificados; backoff y CAPTCHA activados; bloqueo de IP temporal con tope de 24 h.
- [ ] Sin IP en claro en BD (`grep` sobre colecciones); `senales_tmp` con TTL.
- [ ] Canje: segundo P rechazado; segundo F rechazado; interruptor estricto probado.
- [ ] Cupón 30 → 40 solo por suscripción real sin devolución y con otra tarjeta; nunca apilado.
- [ ] Contadores recalculados desde el ledger coinciden con `cuotas_dia`.
- [ ] Restauración de backup probada con el replay de lápidas (05 §11).
- [ ] La política de privacidad y los términos publicados antes de cobrar.
- [ ] `delete_project` por MCP no borra sin aprobación fuera de banda; el código no sirve para otra acción, vencido ni reusado (MCP-09, P-13).
- [ ] Con `--scope read` en stdio, `assemble_video` devuelve 403; token HTTP `read` tampoco puede llamar herramientas `cost` (MCP-05, MCP-25).
- [ ] `tools/list` coincide con el catálogo aprobado de 24 herramientas y con su `catalog_hash` (MCP-01, MCP-21).
- [ ] Binario sin ticket activado: el compilador no carga P1 y `strings` no encuentra plantillas ni rutas del usuario (RE-09, RE-02, P-01).
- [ ] Parchear la comprobación local no produce video (RE-14, P-05, P-11).
- [ ] Respuesta de Cloud alterada por un proxy con CA instalada: rechazada (LIC-06, P-06).
- [ ] Reloj atrasado o adelantado no extiende la gracia de 72 h ni reinicia cuota; levanta `clock_tamper` (LIC-08, P-08).
- [ ] 3.er dispositivo en gratis y 4.º en premium rechazados; copiar el directorio de datos no activa otro equipo (LIC-09, P-09, P-10).
- [ ] Licencia revocada: no renueva ni activa tickets; los proyectos del usuario siguen abriéndose (LIC-13, RE-20).
- [ ] Rotar el paquete P1 con `bundle_min` deja inservible el anterior (LIC-14).
- [ ] Manifiesto de actualización alterado, vencido o más antiguo: rechazado (RE-16, P-19).
- [ ] Bundle macOS firmado, notarizado y con entitlements vacíos: `codesign`, `spctl` y `stapler` en verde (RE-07, RE-08, P-04).
- [ ] Pruebas ofensivas P-01..P-12, P-14..P-18, P-21 y P-22 del doc 19 ejecutadas sobre la versión candidata, con informe firmado.
- [ ] Revisión X5 (docs 18 y 19) sin hallazgos críticos abiertos y `CA-1..CA-4` decididas.

---

## 15. Supuestos numerados (confirmar o corregir)

| # | Supuesto |
|---|---|
| S1 | El dueño abrirá cuenta de Stripe en un país por decidir (Q1); las cifras se muestran para México, EE. UU. e Irlanda. |
| S2 | El precio se cobra en **USD**; si la cuenta liquida en MXN, aplica +2 % de conversión. |
| S3 | El día de cuota es por zona horaria de la cuenta y reloj del servidor (D6). |
| S4 | El tipo de código (P/F) depende del estado premium del dueño al canjear. |
| S5 | «Un solo código del mismo tipo» = un P y un F por vida; existe un interruptor para «uno en total». |
| S6 | Los 2 videos extra son para el **invitado** (no para el dueño). |
| S7 | El dueño no premium recibe un pase de 1 día calendario, elegible dentro de 90 días, máx. 2 en inventario y 12 al año. |
| S8 | Se canjea hasta 14 días tras crear la cuenta del invitado. |
| S9 | Máx. 2 dispositivos activos en gratis, 3 en premium; cambio de dispositivo con espera de 7 días. |
| S10 | Regeneración gratis: 6 por video y 20 por día; premium: tope técnico de 100 por video. |
| S11 | En la web (Fase B), el gratis tiene 1 video/día con prioridad baja (cuenta dentro de los 4). |
| S12 | Pesos de crédito: `low` 1, `medium` 1.5, `high` 2 (a recalibrar con mediciones del VPS, doc 08). |
| S13 | Los días de regalo dan hasta 3 créditos/día de nube. |
| S14 | Reembolso razonable (propuesta: dentro de 7 días del primer cobro); a definir con X4 y el abogado. |
| S15 | Gracia de 3 días en `past_due`. |
| S16 | Paquetes de créditos o prepagos: fuera del MVP. |
| S17 | La Fase B se abre con ≥ 25 pagantes sostenidos dos meses o ≥ 400 en lista de espera. |
| S18 | Máx. 2 canjes elegibles por dueño desde el mismo hash de IP en 7 días. |
| S19 | El MVP es 18+ (09 §5), por lo que no se cobra a menores. |
| S20 | La mezcla de pagantes es 70 % mensual / 30 % anual. |
| S21 | Máx. 4 cupones de referido por cuenta al año. |
| S22 | El tipo de cambio es 18 MXN/USD y 1.15 USD/EUR (ambos [ESTIMACIÓN]). |
| S23 | El Cloud VPS pequeño cuesta ~EUR 5 al mes (sin verificar). |
| S24 | El cálculo base de §6.5 usa la fila de tarjeta internacional de EE. UU. (peor caso, +1.5 %) para mensual y anual; la proporción real de tarjetas internacionales no está medida [ESTIMACIÓN]. |
| S25 | Las conversiones de gratis a premium (3-10 %) son hipótesis sin medir. |
| S26 | Local y MCP exigen cuenta para generar (D12). |
| S27 | Turnstile se acepta como tercero; si no, ALTCHA. |
| S28 | Precios sin impuestos incluidos; Stripe Tax añade el impuesto donde el dueño esté registrado. La obligación de mostrar precios con impuestos a consumidores de la UE queda a revisar por X4. |
| S29 | La `FRL1` dura 48 h y la gracia sin conexión es de 72 h desde el último `iat` (ajustar con datos de uso). |
| S30 | La cuenta Apple Developer (99 USD al año) se contrata antes del primer cobro; Windows y Linux van después. |
| S31 | Los activos P0 (los que el LLM lee) se asumen copiables; solo los P1 se protegen con cifrado. |
| S32 | Ferimenty se distribuye fuera de la Mac App Store (sin App Sandbox obligatorio). |

---

## 16. Preguntas que solo el dueño puede responder

| # | Pregunta |
|---|---|
| Q1 | ¿En qué país y con qué entidad fiscal (persona física o empresa) se abrirá Stripe? Define comisiones, impuestos y si se vende en la UE. |
| Q2 | ¿El día de cuota es por zona horaria del usuario (recomendado) o UTC? |
| Q3 | ¿Confirmas los precios 1.99 mensual / 14.99 anual, o prefieres 2.49-2.99 por la tarifa fija? |
| Q4 | ¿Divisa única en USD, o precios locales (MXN, EUR)? |
| Q5 | ¿Las videos extra son del invitado (recomendado) o del dueño del código? |
| Q6 | ¿Aceptas el modelo de dos fases (Cloud primero, VPS de IA después de ≥ 25 pagantes)? |
| Q7 | ¿Aceptas el cambio de «todo en un VPS» a dos hosts y que la app local exija cuenta? |
| Q8 | ¿Política de reembolsos (propuesta: 7 días del primer cobro) y de baja por piratería (propuesta: sin reembolso por fraude demostrado; aviso previo salvo abuso grave)? |
| Q9 | ¿Apruebas el cambio de política de privacidad: IP hasheada con sal rotativa y TTL de 24 h / 7 d, y banderas de manipulación del cliente (RE-17) sin IP? |
| Q10 | ¿Turnstile (tercero) o ALTCHA (autoalojado)? |
| Q11 | ¿En qué países se vende al inicio (afecta impuestos)? |
| Q12 | ¿Quién custodia la llave raíz de firmas (offline, idealmente en llave de hardware)? |
| Q13 | ¿Contratas ya la cuenta Apple Developer (99 USD al año) para Developer ID y notarización en macOS? Recomendación: sí, es requisito antes del primer cobro. |
| Q14 | ¿Con qué entidad (persona o empresa) y país se firmará el instalador de Windows? Azure Artifact Signing exige organización en EE. UU., Canadá, UE o Reino Unido; si no, un certificado OV de ~150-300 USD al año. Va después de macOS. |
| Q15 | ¿Qué tolerancia a la piratería aceptas (p. ej. % de ingresos) y cuándo se activa la escalada (doc 19 §10, F3)? |
| Q16 | ¿El MCP por stdio por defecto y HTTP solo opcional con TLS? Recomendación: sí. |
| Q17 | ¿Presupuesto para un pentest externo tras la fase de endurecimiento (doc 19 F2)? Recomendación: sí. |
| Q18 | ¿La web expondrá MCP? Recomendación: solo UI al principio; si lo expone, OAuth 2.1 y los controles MCP-xx. |
| Q19 | Decidir **CA-1..CA-4** (sección «Contradicciones abiertas»): A o B en cada una. |

---

## 17. Fuentes y fechas

Leídas el **2026-11-19**: stripe.com/mx/pricing, stripe.com/us/pricing, stripe.com/ie/pricing, docs.stripe.com/currencies, mongodb.com/docs/atlas/reference/free-shared-limitations, mongodb.com/pricing, paddle.com/pricing, lemonsqueezy.com/pricing, polar.sh/docs/merchant-of-record/fees, developers.cloudflare.com/turnstile y /turnstile/plans, resend.com/pricing. Las páginas se leyeron con un extractor automático: reconfirmar antes de cobrar. Pendientes de verificación: precios de VPS pequeños, IVA sobre comisiones de Stripe México, devolución de comisiones en reembolsos, Atlas Flex (backups, regiones), ALTCHA, obligaciones fiscales por país. Documentos internos usados: 19 (controles LIC, MCP, RE; fuentes y verificaciones propias en su §14), 03 (videos por hora), 05 (§0, 3.16, 6.3, 10, 11), 06 (AUT, ADM, PRX, CUO, IPC, LOG), 10 (§1, 3), 11 (§3, 7, 12), GUION-ESFUERZO, ESCENAS-DOS-ETAPAS, 15-17.
