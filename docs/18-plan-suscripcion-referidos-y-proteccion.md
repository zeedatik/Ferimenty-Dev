# 18 - Plan de suscripción, referidos y protección

> Alcance: SOLO PLANEACIÓN. Este documento no implementa nada ni modifica código ni otros documentos (salvo las filas del README y la integración de los docs 19, 21 y 22). Fecha: **2026-11-19**. Complementa 04 (arquitectura), 05 (datos), 06 (seguridad), 09 y 13 (legal y menores), 10 (costos, correo, VPS) y 11 (modo local y MCP). Protección profunda del cliente y del MCP: [19](19-antiingenieria-inversa-y-mcp.md) (usa los mismos nombres de campos, IDs y valores que este documento; §9.13 mapea sus controles). Pagos, fiscal y firma de código: [21](21-pagos-latam-usa-y-fiscal.md). Reembolsos y baja por piratería: [22](22-politica-reembolsos-y-piratería-análisis.md) y la [política](legal/politica-de-reembolsos-y-bajas.md).
>
> Marcas: **[VERIFICADO fuente, 2026-11-19]** = página oficial leída ese día (las comisiones cambian; reconfirmar antes de cobrar). **[ESTIMACIÓN]** = cálculo o supuesto propio. **[PREVIO]** = conocimiento previo, no re-verificado hoy. **[D]** = decisión tomada en este plan (el dueño o Codex pueden corregirla). **S#** = supuesto numerado (§15). **Q#** = pregunta que solo el dueño puede responder (§16). **CA-n** = contradicción abierta entre este plan y el doc 19 que decide el dueño (sección siguiente). Ojo: `Q-01..Q-09` (con guion) son las reglas del motor de cuotas (§7.1), no preguntas. **DD-n** = decisión del dueño del 2026-11-19 (sección siguiente); prevalece sobre el texto anterior. **Integración del 2026-11-20:** el [21](21-pagos-latam-usa-y-fiscal.md) (pagos, fiscal, firma) está integrado en §0, §6, §9.12, §10.4, §10.7, §13, §15, §16 y §17; las cifras traídas de ese documento conservan sus propias marcas **[VERIFICADO]** y **[ESTIMACIÓN]** (tipo de cambio 18 MXN/USD, IVA 16 % sobre comisiones, mezcla de tarjetas: S22, S38-S40).


---

## Decisiones del dueño (2026-11-19)

El dueño respondió las preguntas abiertas con las ocho decisiones del 2026-11-19 (**DD-1..DD-8**) y, el **2026-11-20**, con tres más (**DD-9..DD-11**: firma, telemetría y reembolsos). Prevalecen sobre cualquier texto anterior de este documento y del [19](19-antiingenieria-inversa-y-mcp.md). En el cuerpo, **[DD-n]** marca el cambio que introduce cada una. Cifras nuevas: **[ESTIMACIÓN]** o **[D]** (propuesta calibrable); no se consultaron fuentes web nuevas para esta integración, por lo que no hay marcas **[VERIFICADO]** nuevas salvo lecturas del repositorio.

| ID | Decisión del dueño | Efecto | Cambia (secciones, controles, tareas) |
|---|---|---|---|
| DD-1 | **El plan gratis no exige cuenta.** «Derecho anónimo por instalación»: la app genera un `install_id` aleatorio (almacén seguro del SO, no huella de hardware), pide al servidor una licencia gratis firmada, las cuotas son por `install_id` en el servidor y la aceptación de términos del primer arranque se registra contra `install_id`. Reinstalar puede resetear la cuota: **riesgo residual aceptado**, mitigado con tope de nuevas instalaciones por hash de IP y día, atestación de versión/integridad y topes de referidos. El premium **sí** exige cuenta (correo + usuario) y Stripe | D12 y S26 cambian; Q7 cerrada; el sujeto de licencia, ledger y referidos pasa a ser `instalacion` o `cuenta` | §1, §3.1, §4.3, §5.4, §7.1 (Q-01, Q-10), **§7.5 nuevo**, §8.2, §8.3, **§8.7 nuevo**, §9.3, §9.10, §10.1, §10.2, §11, §13, S9, S26; doc 19: LIC-05, LIC-09, LIC-10, **LIC-16 nuevo**, S-03, T-05; tareas C1, C3, C5, X1, X4; [05](05-modelo-datos-mongodb.md) §3.21 (`aceptaciones` con sujeto instalación) |
| DD-2 | **El premium puede generar sin conexión** (la IA la pone el usuario; el valor está en el diseño del pipeline, el LLM y los prompts). La licencia premium cubre el período de suscripción más una gracia corta, con tope de *lease* de **35 días** aunque el plan sea anual y renovación silenciosa con conexión. Banner desde 4 días antes del vencimiento pidiendo conectarse | **Cierra CA-2** (sin lote de tickets prefirmados; lease con llave sellada al dispositivo). Se documenta la tensión lease largo / revocación rápida | **§9.7bis nuevo**, §9.3 (`exp`), §9.4, §9.7, §9.11, §13 (R19); doc 19: LIC-07, LIC-13, **LIC-17 y LIC-18 nuevos**, MCP-22, QP-03; tareas C1, C5 |
| DD-3 | **El día de cuota se cuenta en UTC** | Anula la zona horaria de la cuenta (D6, Q2 cerrada); `zona` solo sirve para mostrar la hora local del reinicio | §1, §2 (D6), §3.2, §5.4 (`dia_utc`), §7.2, R8, S3; doc 19: LIC-05, LIC-08; tarea C2 |
| DD-4 | **Los 2 videos extra son del invitado.** El dueño no premium recibe 1 día de premium a elegir; el invitado de un código premium recibe 3 días de premium. Premium referente: cupón 30 % al 5.º canje y 40 % si alguno de esos canjeadores luego se suscribe. Sin acumulación; **un solo canje por tipo de código por instalación o cuenta** | Confirma D7 y D8 (Q5 cerrada); el código tipo P solo lo da una suscripción pagada (no un pase) | §8.2, §8.7, S4, S6, S7 |
| DD-5 | **IP con hash y sal rotativa: aprobada**, con retención corta | D9 aprobado (Q9 cerrada salvo la telemetría, CA-5). Aplicado en el borrador de la política de privacidad (2026-11-20) | §4.3, §10.1, **§10.8 nuevo**, §13 (#11); [`legal/politica-de-privacidad.md`](legal/politica-de-privacidad.md) (hecho en el borrador) y [05](05-modelo-datos-mongodb.md) §10 (ajuste pendiente); tarea X4 |
| DD-6 | **No se necesitan 2 hosts al inicio.** Fase A = un solo host pequeño «Ferimenty Cloud» (cuentas premium, licencias, tickets, Stripe, referidos). El VPS de IA solo se renta si la lista de registro anticipado muestra demanda. **Fase W (web)**: página de información con lista de registro anticipado (solo correo + consentimiento, doble confirmación por Resend), cupo de 50, acceso inicial para 10 usuarios activos a la vez, dos planes web | D2 y Q6/Q7 se reencuadran; la «Fase B» pasa a llamarse Fase W; S17 sustituido | §0, §2, §3.1, §4.3, §5.1, §5.3, §6.3, §6.7, **§6.8 nuevo**, §12; **tarea W1 nueva**; CA-6 nueva |
| DD-7 | **Aún no hay firma oficial** en macOS ni Windows: DMG sin firmar con instrucciones (y en Windows instalador o portable sin firma). La app no se ha probado en Windows | La firma/notarización pasa de «crítico del MVP» a **riesgo aceptado temporalmente**; Q13 y Q14 diferidas; nueva tarea **X6**. **Contradicción con el [21](21-pagos-latam-usa-y-fiscal.md) §4.3 (firmar macOS antes del primer cobro): resuelta por DD-9 (CA-7): sin firma solo mientras la app sea gratis** | §9.11, §9.12, §9.13, §13 (#18), §14, S30; doc 19: RE-07, RE-08, RE-13, RE-16, RE-19, **§7.4 nuevo con RE-40..RE-45**, §10, R-8, QP-01; tareas C4b, X3, **X6** |
| DD-8 | **Reembolsos y baja por piratería**: borrador en [`legal/politica-de-reembolsos-y-bajas.md`](legal/politica-de-reembolsos-y-bajas.md) y análisis en [22](22-politica-reembolsos-y-piratería-análisis.md); pagos y fiscal en [21](21-pagos-latam-usa-y-fiscal.md). Datos mínimos: `install_id`, IP con hash y sal rotativa (TTL corto), versión de la app, resultado binario de integridad, contadores; en premium correo, usuario e ID de cliente de Stripe. Sin contenido de videos ni guiones, sin huella de hardware | Q8 delegada a esos documentos; nueva tabla de datos mínimos; **CA-5** (máscara RE-17 frente a resultado binario) | §6.1, §10.6, **§10.8 nuevo**, S14, LIC-15; tarea X4 |
| DD-9 | **Firma (cierra CA-7): opción A.** Sin firma **solo mientras la app sea gratis**: el lanzamiento va con DMG/instalador sin firma, instrucciones de instalación, SHA-256 publicado, firma propia minisign y canal oficial único. **Antes del primer cobro** se paga Apple Developer (USD 99/año) y se firma y notariza macOS; Windows va por Microsoft Store (MSIX, firma gratuita) u OV | El control de firma/notarización vuelve a ser **requisito previo al cobro** (ya no «riesgo aceptado» después de cobrar). Punto de equilibrio de referencia: **12 pagantes** (Apple + Store) y **19** con OV ([21](21-pagos-latam-usa-y-fiscal.md)). La apertura del cobro (X2/Stripe en producción) queda **condicionada a la firma**. RE-40..RE-45 siguen para el periodo gratis. Sustituye en parte a DD-7 | §6.3, §6.5, §9.12, §13 (#17, #18), CA-7 y «Firma: decisión pendiente»; doc 19: RE-07, RE-08, RE-19, RE-45, §7.4, R-8, QP-01, F1; doc 21 §0.5; tareas C4b, X2, X3, X6 |
| DD-10 | **Telemetría de manipulación (cierra CA-5 y Q23): se guarda la máscara de bits** de los controles de integridad que fallaron (RE-17), no solo un binario (el dueño eligió la opción no recomendada por el agente). Límites de privacidad y minimización: sin rutas, sin nombres de archivo y sin identificadores de hardware; solo **bits fijos con significado enumerado** en el doc 19; **retención corta** (90 días [D], por confirmar con el abogado); asociada al `install_id` o a la cuenta; sin contenido de proyectos | Sustituye la regla «solo `integridad_ok` y `build_id`» de DD-8. `integridad_ok` pasa a ser derivado (máscara = 0 y build oficial). La política de privacidad debe mencionar la máscara (hecho en el borrador) | §5.4 (`instalaciones`, `dispositivos`), §9.11, §10.8, §13; doc 19: RE-17, RE-44, QP-07; [`legal/politica-de-privacidad.md`](legal/politica-de-privacidad.md); tareas C1, C4b, X4 |
| DD-11 | **Reembolsos (cierra Q25): se aprueba la propuesta del [22](22-politica-reembolsos-y-piratería-análisis.md)** como propuesta: primer cobro, reembolso sin preguntas dentro de 7 días con 0 % de penalización; después, sin reembolso por «no me gustó» (cancelación sin nuevos cobros y acceso hasta fin del periodo); anual días 8-30 prorrateado menos la comisión de la pasarela (≈ 7 %, por confirmar); baja por piratería con aviso, suspensión y baja, con dos señales más revisión humana y apelación de 30 días. **Todo sujeto a revisión de un abogado**. El borrador [`legal/politica-de-reembolsos-y-bajas.md`](legal/politica-de-reembolsos-y-bajas.md) queda «aprobado por el dueño como propuesta, pendiente de revisión legal» | Q8 y Q25 cerradas; X2 puede implementar reembolsos y avisos con esa política; el texto definitivo espera al abogado | §10.9, S14, LIC-15; tareas X2, X4, C1 (`reembolsos`, `bajas`) |

**Decisiones del 2026-11-20 (DD-9..DD-11):** cierran **CA-7** (DD-9), **CA-5 y Q23** (DD-10) y **Q25** (DD-11); DD-9 sustituye en parte a DD-7 y DD-10 a la regla de DD-8 sobre el resultado binario. **Pendiente, no bloqueante (Q20):** el dueño pidió ver las alternativas B y C de los planes web; ya están descritas en §6.8 (A: dos planes con tope mensual; B: un solo plan web de pago más gratis 1 video/día; C: limitado con 6 videos/día literales a ≥ USD 5.99). Se decidirá más adelante, al abordar la versión web.

**Contradicciones cerradas por estas decisiones:** CA-2 (DD-2); CA-5 (DD-10) y CA-7 (DD-9); Q23 (DD-10) y Q25 (DD-11); además Q2 (DD-3), Q5 (DD-4), Q6 y Q7 (DD-1, DD-6), Q9 salvo la telemetría (DD-5), Q13 y Q14 (DD-7). **Siguen abiertas, con recomendación:** CA-1, CA-3 (la recomendación cambia a B por el reparto), CA-4 (sin los tickets de 72 h) y CA-6 (Q20, con resolución numérica propuesta). Preguntas nuevas: Q20-Q26 (§16).

---

## Preguntas abiertas del dueño (lista única)

Solo lo que el dueño debe decidir; el texto completo de cada pregunta está en §16 y las contradicciones `CA-n` en la sección siguiente. «Espera» indica qué trabajo y de quién detiene la decisión. Cada fila tiene una recomendación: sin respuesta se trabaja con ella como valor provisional.

### Bloquean trabajo (decidir primero)

| # | Decisión | Recomendación | Espera |
|---|---|---|---|
| 1 | **CA-1 y CA-4** (Q19): cuándo se acuña el ticket `video` y su caducidad | A en CA-1 (ticket por proyecto, al primer paso que necesita activos P1); en CA-4, 15 min para activar y 12 h para cerrar | **C1 (Claude)** no puede congelar `FTK1` ni la API; detrás esperan C4b, C5 y X2 |
| 2 | **CA-3** (Q19): quién implementa en Cloud los endpoints de licencias, tickets, llaves y revocación | B: tarea C6 (Claude), reparto 27/27 | **X1 (Codex)**, que no sabe si incluye esos endpoints, y C6 |
| 3 | ~~**CA-5 y Q23**~~ **CERRADA por DD-10 (2026-11-20)**: se guarda la máscara de bits RE-17 con los límites de §10.8 | Decidido (la opción que el agente no recomendaba) | **C1** (esquema de `instalaciones` y `dispositivos`), C4b (RE-17), X4 (privacidad) |
| 4 | **Q24**: ¿se conserva `huella_tarjeta_hmac`? | Sí: HMAC de la huella de Stripe, vida de la cuenta, declarada en privacidad (sirve contra autoreferidos y antifraude) | **C1** (esquema `suscripciones`), C3, X4 |
| 5 | **Q1 (con Q3, Q4 y Q11)**: entidad fiscal, pasarela, precios, divisa y países de venta | Stripe México como persona física con actividad empresarial (confirmar RFC y alta; llevar las 8 preguntas de [21](21-pagos-latam-usa-y-fiscal.md) §2.5 a un contador); PayPal micropagos como segundo método a solicitar; USD 1.99 / 14.99 y MXN 35 / 269; vender solo en México y EE. UU. al inicio | **X2 (Codex)**, las pantallas de precios de X4 y la apertura del cobro |
| 6 | ~~**Q25 (Q8)**~~ **CERRADA por DD-11 (2026-11-20)**: política aprobada como propuesta, sujeta a abogado ([22](22-politica-reembolsos-y-piratería-análisis.md)) | Aprobada: garantía de 7 días del primer cobro sin penalización; sin reembolso por «no me gustó» después; anual días 8-30 discrecional con ≈ 7 %; escala aviso → suspensión → baja con dos señales y revisión humana; apelación de 30 días. «No reembolsar nunca» es inviable en México, Argentina, Brasil y la UE | **X4** (legal definitivo), **X2** (reembolsos y avisos), C1 (`reembolsos`, `bajas`) |
| 7 | ~~**CA-7, «Firma: decisión pendiente»**~~ **CERRADA por DD-9 (2026-11-20)**: opción A. Quedan por confirmar, sin bloquear: si se publica el nombre legal como firmante en Apple y Windows por Store u OV | Decidido: sin firma solo mientras sea gratis; Apple Developer y firma/notarización antes del primer cobro; Windows por Store (MSIX) u OV | **C4b** (RE-07/08/19 dentro o fuera del MVP), **X6** (empaquetado), X3 (secretos de firma) y la apertura del cobro. No bloquea C1, C2, C3, C4a, X1, X5 ni W1 |
| 8 | **Q12**: custodia de la llave raíz | El dueño, en una llave de hardware, con copia offline cifrada en dos lugares | **X3** (procedimiento) y la ceremonia de llaves de C1 |

### Se pueden decidir después (con valor provisional)

| Decisión | Recomendación | Hace falta antes de |
|---|---|---|
| **CA-6 y Q20**: planes web (precios y topes). **PENDIENTE (no bloqueante):** el dueño pidió ver las alternativas B y C de §6.8 (B: un solo plan web de pago más gratis 1 video/día; C: limitado con 6 videos/día literales a ≥ USD 5.99); se decidirá al abordar la versión web | A de §6.8 (dos planes con tope mensual): limitado USD 1.49 con 20 créditos al mes; ilimitado (Premium) con 40 | La Fase W |
| **Q21**: umbral para rentar el VPS de IA | 25 pagantes sostenidos y 40 de 50 cupos (el equilibrio de la Fase W es 41-47, §6.5) | Rentar el VPS |
| **Q22**: quién prueba la app en Windows y cuándo | El dueño, antes de anunciar soporte | Cerrar X6 (criterio f) |
| **Q10**: Turnstile o ALTCHA | Turnstile; X1 lo implementa detrás de un puerto | Abrir el registro |
| **Q15**: tolerancia a la piratería y activación de F3 | Los disparadores de [19](19-antiingenieria-inversa-y-mcp.md) §10 | Tras F1 |
| **Q16**: MCP por stdio por defecto y HTTP opcional con TLS | Sí (C4a lo asume mientras tanto) | Ofrecer HTTP |
| **Q17**: presupuesto de un pentest externo | Sí, tras F2 | Escalar |
| **Q18**: ¿la web expone MCP? | No al inicio | La Fase W |
| **Q26**: datos del titular, jurisdicción y correos de los textos legales | Decidir tras Q1; X4 redacta sin ellos | Publicar los textos legales |

Cerradas o absorbidas: Q2, Q5, Q6, Q7, Q9, Q13 y Q14 (en CA-7), Q23 (DD-10) y Q25 (DD-11); CA-5 (DD-10) y CA-7 (DD-9).

---

## Instrucciones para Codex

**Qué leer, en este orden:** (0) este bloque, «Decisiones del dueño» (DD-1..DD-11), «Preguntas abiertas del dueño» y «Firma: decisión pendiente» (cerrada por DD-9); (1) este documento (18) completo; (2) [19](19-antiingenieria-inversa-y-mcp.md) (controles `LIC-xx`, `MCP-xx`, `RE-xx`; §9.13 de este plan los mapea); (3) [21](21-pagos-latam-usa-y-fiscal.md) (pagos, fiscal, firma); (4) [22](22-politica-reembolsos-y-piratería-análisis.md) (reembolsos, baja por piratería, aceptación); (5) [05](05-modelo-datos-mongodb.md) (§3.20-3.21 aceptaciones, §10) y [06](06-plan-de-seguridad.md); (6) los borradores de `docs/legal/` (términos, contrato y licencia, uso aceptable, privacidad y política de reembolsos). Contexto opcional: [10](10-almacenamiento-costos-y-proveedores.md) y [11](11-modo-local-y-mcp.md) §3 y §7.

**Qué te toca (X1..X6), qué puede empezar ya y qué espera:**

| Tarea | Estado | Espera a |
|---|---|---|
| X1 Auth de Cloud | **Empieza ya** (registro premium, login, A2F, límites, hash de IP, registro de dispositivos; **alta de instalaciones anónimas** con tope por hash de IP y prueba de trabajo, DD-1; lista de registro anticipado, DD-6; CAPTCHA detrás de un puerto, valor provisional Turnstile) | Los endpoints de licencias, tickets, llaves y revocación esperan a **C1** y a **CA-3** (quién los escribe) |
| X2 Stripe | **Espera** | **C1** (`suscripciones`, `derechos`, `eventos_pago`, `reembolsos`), **Q1** (pasarela, entidad y precios) **DD-9** (la apertura del cobro y Stripe en producción esperan la firma; se puede desarrollar en modo de prueba) y la política de reembolsos **aprobada por DD-11** como propuesta (reembolsos y avisos de §10.9, sujetos al abogado). PayPal queda como interfaz hasta aprobar los micropagos |
| X3 Despliegue y operaciones | **Parcial ya** (VPS, Mongo, TLS, secretos, backups) | X1/X2 para alertas de fraude y de disputas; **Q12** para la custodia de la raíz; **DD-9** para los secretos de firma (se necesitan antes del primer cobro) |
| X4 Legal y pantallas | **Legal ya**: los cinco borradores recibieron los cambios de los docs 18, 21 y 22 (2026-11-20); completar y ajustar. Los `[POR COMPLETAR]` de datos del titular esperan **Q1 y Q26**. **Pantallas** (precios, facturación, referidos y las siete casillas de §10.9) | **C1, C2 y C3** (contratos y motores); DD-11 (reembolsos aprobados como propuesta; el texto definitivo espera al abogado) y DD-10 (la privacidad menciona la máscara de integridad) |
| X5 Revisión crítica | **Empieza ya** (alcance ampliado: también 21, 22, los borradores legales y las contradicciones CA-1, CA-3, CA-4 y CA-6, y la coherencia de DD-9..DD-11 con el resto) | Nada |
| X6 Portabilidad Windows/Linux de la app local | **Empieza ya** (inventario, rutas, CI); la prueba real en Windows la hace el dueño (nunca se ha probado) | El motor de TTS alternativo espera [12](12-voces-incluidas.md); el empaquetado (punto 7) sigue **DD-9**: sin firma mientras sea gratis; MSIX/Store u OV y firma de macOS antes del primer cobro |

**Qué espera a C1:** X2, las pantallas de X4, C4b, C5, C6 (si CA-3 = B) y, en X1, los dispositivos y los endpoints de licencia. **Pueden empezar ya:** C1 (en borrador; no se congela sin CA-1, CA-4 y Q24; CA-5 ya está resuelta por DD-10: `banderas_integridad` como máscara), C2, C3, C4a, X1 (auth, instalaciones, lista de registro), X3-infra, X4-legal, X5, X6 (inventario y CI) y la maqueta de W1.

**Cambios en otros documentos aún no hechos** (X5 los verifica y propone): [05](05-modelo-datos-mongodb.md) §10 y 06 PRX-05 («no se persiste IP», matizado por DD-5), 09 §14 y 13 (reembolso a menores, prioridad de menores sobre la escala de piratería), 10 (costos: Cloud VPS, Stripe, avisos de renovación) y 11 §3.

**Qué debes devolver:** una **revisión crítica de lo que se te pasó** (docs 18, 19, 21 y 22, los borradores legales, las `CA-n`, DD-1..DD-11, §7.5, §9.7bis, §10.9, los números de §6 y el reparto de §12) en un archivo nuevo, `docs/20-revision-codex-plan-suscripcion.md`, con hallazgos agrupados por severidad (**crítico, alto, medio, bajo, informativo**). Cada hallazgo lleva: ID (`H-n`), sección afectada, descripción con evidencia, riesgo, propuesta (aceptar, cambiar o preguntar al dueño) y, si aplica, la `CA-n`, `S#` o `Q#` relacionada. Cierra con una lista de preguntas nuevas para el dueño, sin repetir las de «Preguntas abiertas del dueño» ni las de §16.

**Reglas:** no edites los docs 18, 19, 21, 22 ni 05 (propón los cambios en el 20); `docs/legal/` sí es del área de X4; no cambies las reglas del dueño (§3.1, §8.1); no implementes antes de que exista C1; escribe solo en las áreas que posees (§12.2).

---

## Contradicciones abiertas

Contradicciones de fondo entre este plan y el doc 19 que **el dueño debe decidir**. Mientras tanto, el texto de ambos documentos sigue la opción marcada «vigente» y lleva la marca `[CA-n]`.

| ID | Tema | Opción A | Opción B | Recomendación |
|---|---|---|---|---|
| CA-1 | Cuándo se acuña el ticket `video` y qué cuenta como video | **(vigente, este plan §7.1 Q-02, §11)** Un ticket `video` por proyecto (`proyecto_ref`), emitido al primer paso que necesita activos P1 (guion con prompts del autor, escenas o ensamblado). Cuenta una unidad al emitirse; se devuelve si vence sin activar. Re-ensamblar o exportar con el ticket vigente no cuenta | (doc 19 original §3.2) El ticket se acuña solo al llegar a `assemble_video` o al ensamblado de `run_all`, con reserva y cierre; las etapas previas no consumen cuota | **A.** El compilador de escenas necesita las llaves P1 antes del ensamblado, así que B obligaría a entregarlas sin ticket o a partir el paquete en dos; además B permite gastar LLM y escenas sin cuota |
| ~~CA-2~~ | Generación sin conexión | **CERRADA por DD-2 (2026-11-19).** El premium genera sin conexión con un *lease* de licencia de hasta 35 días y una llave de lease sellada al dispositivo (§9.7bis) | Se descarta el lote de tickets prefirmados (6 premium / 2 gratis, 72 h) | Decidido: premium sin conexión por lease; gratis no genera sin red (opción B para gratis). El costo de una fuga cambia: R-1 se amplía (riesgo R19) |
| CA-3 | Quién implementa en Cloud los endpoints de licencias, tickets, llaves y revocación (hueco de reparto) | Ampliar **X1 (Codex)**: +2 puntos (con los puntos de §12.1 tras DD-1, DD-6 y DD-7: Codex 29, Claude 25 ≈ 54/46) | Nueva tarea **C6 (Claude)**: +2 puntos (Claude 27, Codex 27 = 50/50) | **B (cambia por DD-1, DD-6 y DD-7).** X1 ya suma el alta de instalaciones y la lista de registro, y X6 (Codex, +5) desequilibra: la opción A dejaría 29/25. Con C6 el reparto queda 27/27. A sigue siendo válida si el dueño prefiere que Codex posea todo el servicio |
| CA-4 | Caducidad del ticket | **(vigente, §7.4)** `emitido` expira a las 6 h sin activar; `activado`, a las 12 h sin cierre | (doc 19 original LIC-04) `exp` ≤ 15 min y reserva de 15 min sin recibo | **15 min para activar** (se activa al iniciar), y 12 h para cerrar (DD-2 elimina los tickets prefirmados de 72 h). Reduce la ventana de intercepción sin cortar videos largos |
| ~~CA-5~~ | Telemetría de manipulación (nueva, DD-5/DD-8). **CERRADA por DD-10** | (doc 19 RE-17 y §9.11) Máscara de bits (`sig_invalid`, `pack_hash_mismatch`, `debugger_seen`, `dyld_env`, `clock_tamper`, `unsigned_build`) guardada en `dispositivos.banderas` | (lista de datos mínimos del dueño) Solo un **resultado binario de integridad** y `build_id` | **CERRADA por DD-10 (2026-11-20): se elige A (el dueño eligió la opción no recomendada por el agente).** Se persiste la máscara de bits (RE-17) con los límites de §10.8: sin rutas, nombres de archivo ni identificadores de hardware; bits fijos enumerados en el doc 19; retención corta; ligada a `install_id` o cuenta; sin contenido. Recomendación original (descartada): B, solo `integridad_ok` y `build_id` |
| CA-6 | Planes web (nueva, DD-6) | El dueño pidió dos planes web: uno **limitado** (p. ej. 6 videos/día) y uno **ilimitado** con el tope de uso justo ya definido (40 créditos/mes, §6.6) | Diferenciar por tope mensual y prioridad, no por tope diario | **B, con números (§6.8):** ambos planes llevan **tope mensual de créditos**: limitado **20 créditos/mes** (los 6 videos/día solo como freno de ráfagas) a **USD 1.49/mes**; ilimitado = Premium, **40 créditos/mes**, USD 1.99/mes o 14.99/año. «6 videos/día» sin tope mensual son 180 créditos (peor caso ≈ USD 4.97), 4.5 veces el del ilimitado (≈ 1.10). Alternativas (un solo plan web; 6/día literal a ≥ USD 5.99) en §6.8. Decide el dueño (Q20); no bloquea trabajo hasta la Fase W |
| ~~CA-7~~ | Firma de código antes de cobrar (nueva; DD-7 frente al [21](21-pagos-latam-usa-y-fiscal.md) §4.3). **CERRADA por DD-9** | (DD-7 y [19 §7.4](19-antiingenieria-inversa-y-mcp.md)) Lanzar, y según el 19 también cobrar, sin firma oficial; firmar al llegar a X pagantes (macOS 10; Windows 25 y X6) | ([21](21-pagos-latam-usa-y-fiscal.md) §0.5 y §4.3) Pagar Apple Developer (USD 99/año) y notarizar **antes del primer cobro**; Windows por Microsoft Store (MSIX) u OV | **CERRADA por DD-9 (2026-11-20): opción A en lo esencial** (sin firma solo mientras la app sea gratis; firmar antes del primer cobro). Opciones y análisis conservados en la sección siguiente |

Resueltas **sin** decisión del dueño (solo redacción): AES-256-GCM, 2 dispositivos gratis (sustituido por DD-1: una instalación = un derecho), día de cuota por zona de la cuenta (sustituido por DD-3: UTC), nombres de campos (`tid`, `did`, `jti`, `sub`), `completar` en lugar de «recibo»; el detalle está en [19 §0.3](19-antiingenieria-inversa-y-mcp.md).

---

## Firma: decisión pendiente

> **CERRADA por DD-9 (2026-11-20): opción A.** Sin firma solo mientras la app sea gratis (DMG/instalador sin firma, instrucciones, SHA-256, minisign, canal oficial único); antes del primer cobro se paga Apple Developer (USD 99/año) y se firma y notariza macOS, y Windows va por Microsoft Store (MSIX) u OV. El control de firma/notarización es requisito previo al cobro; equilibrio de referencia: 12 pagantes (Apple + Store) y 19 con OV; la apertura de X2/Stripe en producción queda condicionada a la firma; RE-40..RE-45 siguen para el periodo gratis. Lo que sigue se conserva como análisis.
**Qué se contradice.** (1) **DD-7 (2026-11-19):** lanzar con un DMG sin firmar con instrucciones (y en Windows, instalador o portable sin firma); la firma pasa a «riesgo aceptado temporalmente». El texto del dueño **no dice** si se cobra antes de firmar. (2) **[21](21-pagos-latam-usa-y-fiscal.md) §0.5 y §4.3:** Apple Developer (USD 99/año) y notarización **antes del primer cobro**, porque sin firma Gatekeeper «rompe la compra»; el costo en conversión y soporte «es alto y no está cuantificado». (3) **[19](19-antiingenieria-inversa-y-mcp.md) §7.4, RE-45 y QP-01:** dan por aceptado cobrar sin firma y firmar a los 10 pagantes sostenidos (macOS) o 25 más X6 (Windows). Nadie ha decidido entre ellas: **elige el dueño**.

**Hechos para decidir** (de [21](21-pagos-latam-usa-y-fiscal.md) §4, con sus marcas): Apple Developer Program USD 99/año **[VERIFICADO developer.apple.com, 2026-11-19]**; persona física con **nombre legal exacto**, que aparece como firmante; la notarización va incluida **[ESTIMACIÓN]**. **Azure Artifact Signing no está disponible para una persona física en México** **[VERIFICADO learn.microsoft.com, 2026-11-10]**; rutas en Windows: Microsoft Store (MSIX, firma gratis, requiere probar la compatibilidad) o certificado OV (~USD 100-300/año), que además arranca sin reputación en SmartScreen. Sin firma, desde macOS Sequoia el usuario debe ir a Ajustes > Privacidad y seguridad > «Abrir de todos modos» (ya no hay Control-clic) **[secundarias]**.

| Opción | Qué implica | Costo y punto de equilibrio (c = 1.32, §6.5) | Confianza y cuotas de cobro |
|---|---|---|---|
| **A. Lanzar sin firma solo con el plan gratis; no cobrar hasta firmar** | Se firma (Apple; Windows por Store u OV) justo antes de abrir el cobro | Hasta el cobro, solo la Fase A (USD 7.2/mes) sin ingresos. Desde el cobro, equilibrio **12** pagantes (Apple + Store) o **19** (Apple + OV) | Nadie paga con una instalación que advierte. Sin comisiones ni disputas mientras no hay cobro; el gratis pierde parte de las instalaciones por las advertencias (no medido) |
| **B. Firmar antes del primer cobro** | Apple Developer y notarización (RE-07, RE-08 vuelven a MVP; P-04 y P-22 en el criterio de salida); Windows por Store u OV | USD 99/año ≈ 8.25/mes: equilibrio **12** (Store) o **19** (OV); con contador **42** | Mejor: sin advertencia de Gatekeeper, integridad verificada por el sistema. Hay que decidir si se publica el nombre legal como firmante |
| **C. Cobrar sin firma y firmar al llegar a un umbral** (el de 19 §7.4: 10 pagantes macOS, 25 Windows + X6) | Se cobra con el DMG sin firmar y las medidas RE-40..RE-45 | Equilibrio inicial **6** pagantes (sin contador), **29** con contador; al firmar macOS sube a 12 | Peor: los primeros pagantes instalan con «Abrir de todos modos» y sin verificación del sistema; posible aumento de reembolsos por fallo de instalación (cada reembolso pierde la comisión no devuelta: USD 0.29-0.35 en mensual, 0.94-1.38 en anual, [21](21-pagos-latam-usa-y-fiscal.md) §1.3) y de disputas (MXN 150 ≈ USD 8.33, 4.2 cobros de USD 1.99). Visa marca «no conforme» desde 5 casos y 0.5 % ([22](22-politica-reembolsos-y-piratería-análisis.md) §4.2) |

Las comisiones de Stripe y PayPal **no dependen de la firma**: cambia el costo fijo (equilibrio), el riesgo de disputas y la confianza. **Análisis, no decisión:** el [21](21-pagos-latam-usa-y-fiscal.md) recomienda B para macOS (USD 99 son ≈ 6-7 pagantes de equilibrio frente a una fricción mayor sin cuantificar) y Windows por Store solo si X6 confirma la compatibilidad MSIX; si el dueño mantiene DD-7 a la letra, A es coherente con él y C exige avisar en la pantalla de pago.

**Qué trabajo espera esta decisión:** C4b (RE-07, RE-08, RE-19 dentro o fuera del MVP), X6 punto 7 (empaquetado: portable o instalador sin firma, o MSIX), X3 (custodia de los secretos de firma, Q12), X4 (texto de instalación y de confianza), X2 (apertura del cobro) y los costos fijos de §6.3 y §6.5. **No la esperan:** C1, C2, C3, C4a, X1, X5, W1. Preguntas: (1) ¿A, B o C? (2) ¿Se publica el nombre legal de la persona física como firmante en Apple? (3) ¿Windows por Store, OV o sin firma hasta X6? **Q13 y Q14 quedan absorbidas por esta decisión (CA-7).**

---

## 0. Resumen ejecutivo

1. **Precio recomendado: Premium USD 1.99/mes o USD 14.99/año** (equivale a 1.25/mes, 37 % menos); **MXN 35/mes y MXN 269/año con tarjeta mexicana**, cobrado en MXN sin conversión ([21](21-pagos-latam-usa-y-fiscal.md) §3). Gratis: 4 videos al día, regeneración limitada, esfuerzo solo `low` y `medium`, **sin cuenta** (derecho anónimo por instalación, DD-1). [D]
2. **El precio mensual de 1-2 USD es viable con pasarela directa, no con un MoR**: la tarifa fija pesa 15-20 % a USD 1.99 (§6.1). **Pasarela principal: Stripe México** (persona física con actividad empresarial, sin persona moral, [21](21-pagos-latam-usa-y-fiscal.md) §2.2), con **PayPal micropagos como segundo método a solicitar** (a USD 1.99 deja un neto de 1.73-1.84 frente a 1.64-1.70 de Stripe, §6.1b; PayPal la aprueba caso por caso y la aplica a todos los cobros de la cuenta). Con un «merchant of record» (MoR) como Paddle o Polar (5 % + USD 0.50) se pierde ~30 % del cobro mensual; Lemon Squeezy cierra el 2027-03-31. Los MoR solo salen a cuenta en el plan anual (~8 %).
3. **Autoridad en el servidor**: nace un servicio externo **«Ferimenty Cloud»** (cuentas, A2F, suscripción, cuotas, referidos, licencias y tickets), en **un solo host pequeño** en la Fase A (el VPS de IA es un segundo host solo si la Fase W se justifica, DD-6), con **Mongo propio** (replica set de un nodo + backups cifrados). **Atlas M0 se descarta para producción** (sin backups estables, 512 MB, 100 ops/s, pausa a los 30 días sin conexiones; §5.2). El cliente (web o local) nunca decide cuotas: pide **tickets de un solo uso** firmados.
4. **Infraestructura por fases**: Fase A (solo Cloud + app local, costo fijo ~USD 7/mes) y Fase B (añade el VPS de IA para la web, ~USD 53/mes). **Punto de equilibrio** (c = 1.32, §6.5): Fase A **12 pagantes** con Apple Developer y Microsoft Store, **19** con certificado OV en vez de Store, **42** si además se paga contador (~USD 30/mes, supuesto); **6 solo si no hay firma ni contador** (decisión CA-7, «Firma: decisión pendiente»). Fase W: **41** sin firma y **47** con Apple Developer. La Fase B se llama ahora **Fase W (web)** y se abre con el umbral de §6.8. [ESTIMACIÓN]
5. **«Ilimitado» honesto**: sin tope en la app local (el cómputo lo pone el usuario); en la web, **40 créditos de servidor al mes** (≈ 40 videos `low`, 26 `medium` o 20 `high`) y se comunica como «uso creativo generoso» (§6.6).
6. **Referidos**: reglas del dueño aplicadas literalmente, con antifraude (canje «elegible» solo si el invitado espera 24 h, completa ≥ 1 video por ticket y no es la misma instalación ni el mismo hash de IP; DD-1, DD-4) y topes (§8).
7. **Protección local**: honestidad primero. Un binario local no es inviolable. Se mueve el valor al servidor: licencia Ed25519 vinculada a dispositivo, tickets de un solo uso, ledger en servidor y **activos internos (P1) cifrados cuyas llaves solo entrega el servidor al activar el ticket** (§9). El MCP se trata como superficie hostil (§9.8) y los controles del doc 19 se mapean en §9.13.
8. **Reparto**: Claude C1-C5 (C4 = C4a + C4b), Codex X1-X6, más W1 (Claude) y C6 condicional, ~50/50 por esfuerzo (§12.1); empiezan ya C1 (fundacional), C2, C3, C4a, X1, X4-legal, X5, X6 y parte de X3 (§12).

---

## 1. Glosario

| Término | Significado |
|---|---|
| Premium | Cuenta con derecho vigente de uso ilimitado (suscripción pagada o días regalados). |
| Gratis | Cuenta sin derecho premium vigente. |
| Derecho (entitlement) | Estado calculado en servidor: plan efectivo, esfuerzo máximo, fecha premium, bolsa de videos extra. |
| Licencia | Documento firmado (Ed25519) que declara los derechos de un sujeto (instalación anónima o cuenta) en un dispositivo por un plazo corto (gratis 48 h; premium: *lease*, §9.7bis). Informativo: no es la autoridad final. |
| `install_id` / derecho anónimo | Identificador aleatorio de una instalación (128 bits, almacén seguro del SO, sin huella de hardware) al que el servidor liga la licencia gratis, las cuotas y la aceptación de términos sin crear cuenta (§7.5). |
| Lease | Licencia premium de larga vigencia: cubre el período de suscripción más una gracia corta, con tope de 35 días, y permite generar sin conexión (§9.7bis). |
| Ticket | Autorización firmada de **un solo uso** para un video (o una regeneración). Se emite antes de generar y descuenta el ledger. |
| Ledger | Libro de uso append-only en servidor; la fuente de verdad de «cuántos videos ya generó». |
| Código de referido | Cadena única por cuenta. Su tipo depende del estado del dueño al canjearlo: **premium-code (P)** o **free-code (F)**. |
| Pase de día | Derecho de 1 día premium que el dueño de un free-code activa cuando quiere. |
| Día de cuota | Día calendario **UTC** según el **reloj del servidor** (S3, DD-3). |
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
| D3 | **Stripe México** (Checkout + Billing + Customer Portal + webhooks; persona física con actividad empresarial) como pasarela principal; **PayPal con micropagos** como segundo método a solicitar; MoR descartado salvo decisión fiscal del dueño (Q1) | 6 |
| D4 | Precios USD 1.99 mensual / 14.99 anual globales y MXN 35 / 269 con tarjeta mexicana; venta inicial solo en México y EE. UU. más los países que autorice el contador; impuestos: Stripe Tax en modo sin código (0.5 %) donde el dueño se registre | 6 |
| D5 | Tope web premium: 40 créditos/mes; local sin tope | 6.6 |
| D6 | Día de cuota en **UTC**, reloj del servidor (DD-3; sustituye la zona de la cuenta) | 7.2 |
| D7 | Interpretación de «mismo tipo de código»: un P y un F en la vida (la estricta es un interruptor) | 8.2 |
| D8 | Videos extra del free-code al **invitado**; el dueño recibe 1 pase de día | 8.3 |
| D9 | Señales antifraude mínimas: IP hasheada con sal rotativa, TTL corto, sin perfilado (**aprobado por el dueño, DD-5**) | 10.1 |
| D10 | Licencia `FRL1` Ed25519 vinculada a dispositivo: gratis 48 h con gracia de 72 h; premium *lease* de hasta 35 días con generación sin conexión (DD-2) | 9 |
| D11 | Los activos **internos (P1)** del pipeline viajan cifrados y su llave se entrega al activar el ticket; los que el LLM debe leer (P0) se sirven solo con licencia válida y se asumen copiables | 9.5 |
| D12 | **Cuenta solo para premium**; el gratis local usa derecho anónimo por instalación (DD-1; cambia doc 11 §3) | 4.3, 7.5 |
| D13 | Un único `EntitlementGate` en `ferimenty-app`; MCP con 24 herramientas clasificadas, ámbitos (también en stdio) y confirmación fuera de banda para acciones destructivas | 9.8 |
| D14 | Respuestas de Cloud firmadas, tiempo del servidor, revocación con `rev_epoch` y `min_version` | 9.3, 9.11 |
| D15 | Telemetría mínima de manipulación (banderas RE-17) dentro de las peticiones de ticket y licencia (requiere Q9) | 9.11 |
| D16 | Build y release endurecidos; **firma oficial diferida: riesgo aceptado temporalmente** con medidas compensatorias (DD-7) | 9.12 |
| D17 | Derecho anónimo por instalación (`install_id`) con riesgo de reinstalación aceptado | 7.5 |
| D18 | Lease premium de 35 días, gracia de 3 días, banner a 4 días | 9.7bis |
| D19 | Fase A en un solo host; Fase W (web) con lista de registro, cupo de 50 y 10 usuarios activos | 6.8 |
| D20 | Dos proveedores de pago posibles (Stripe y PayPal) en el mismo motor de derechos, con idempotencia por proveedor; una suscripción activa por cuenta | 5.4, 10.4 |

---

## 3. Planes y reglas del negocio (las del dueño, literalmente)

### 3.1 Estructura de planes

| | **Gratis** | **Premium** |
|---|---|---|
| Precio | 0 | USD 1.99/mes o USD 14.99/año; MXN 35/269 con tarjeta mexicana [D] |
| Cuenta | **No**: derecho anónimo por instalación (§7.5) [DD-1] | **Sí**: correo + usuario, y Stripe |
| Videos | Máximo **4 al día** (día de cuota, §7.2) | Uso libre e «ilimitado» (local sin tope; web con uso justo, §6.6) |
| Regeneración de escenas | Limitada: **6 por video y 20 por día** [D, S10] | Libre (tope técnico anti-bucle: 100 por video) |
| Esfuerzo del guion (GUION-ESFUERZO) | Solo `low` y `medium` | `low`, `medium` y `high` |
| Control por IA | MCP con cualquier LLM o IA local, bajo los mismos límites | Igual, sin límites de negocio |
| Nube (IA integrada en el VPS, Fase W, §6.8) | 1 video/día con prioridad baja [D, S11] | 40 créditos/mes, prioridad normal |
| Referidos | Sí (free-code) | Sí (premium-code) |

### 3.2 Mensajes de venta (borrador para X4)

- Titular: «Crea sin contar videos. Por menos de lo que cuesta un café al mes.»
- Gratis: «Empieza ya: 4 videos al día, sin tarjeta y sin cuenta.»
- Premium: «Videos sin límite diario en tu equipo, esfuerzo `high` (guiones a fondo) y regeneración libre. USD 1.99 al mes; o USD 14.99 al año (ahorras 37 %). Cancela cuando quieras en un clic y, si es tu primer cobro, tienes 7 días de garantía sin preguntas.»
- Tope web (no suena a límite): «En la nube tienes 40 créditos al mes, suficientes para un video casi cada día. En tu app local, sin tope.»
- Referidos: «Invita y gana: tus amigos reciben 3 días premium y tú ganas hasta 40 % en tu próximo mes.»
- Mensaje al llegar al límite gratis (front y MCP): «Hoy usaste tus 4 videos. Se renuevan a las 00:00 UTC (la app muestra esa hora en tu zona). Con Premium sigues sin esperar.» Nunca amenazante ni con cuenta regresiva engañosa.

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
  subgraph cloud["Ferimenty Cloud (autoridad, host unico en Fase A)"]
    API["API HTTPS: auth, derechos, tickets, referidos"]
    DB[("Mongo propio")]
    SIGN["Firma Ed25519 + llaves de activos"]
  end
  subgraph ia["VPS de IA (Fase W, solo si hay demanda)"]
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
| 11 §3, §12 | «Local sin cuentas, sin cuotas de negocio» pasa a **local con instalación registrada (anónima, `install_id`) y tickets**; la cuenta solo es obligatoria para premium (D12, DD-1). Sin instalación registrada o sin licencia vigente no se genera (sí se puede abrir y editar proyectos existentes). La declaración 18+ y el texto de consentimiento del primer arranque (11 §3) se registran contra `install_id` (§7.5). |
| 04 / 05 | «Todo en UN solo VPS» se mantiene en la **Fase A** (un solo host «Ferimenty Cloud»: identidad, derechos, tickets, referidos, lista de registro) y pasa a **dos hosts** (Cloud y VPS de IA: proyectos, trabajos) solo si la Fase W se justifica (DD-6, §6.8). `usuarios`, `credenciales`, `sesiones`, `tokens_verificacion`, `cuotas_uso` y `uso_eventos` se alojan en la BD de Cloud; `proyectos` y demás referencian `usuario_id`. Alternativa de un solo host: §5.3. |
| 05 §10 y 06 PRX-05 | «No se persiste IP»: se matiza con D9, **aprobado por el dueño (DD-5)**: IP con hash y sal rotativa, TTL corto (§10.1). Política de privacidad: **aplicado en el borrador** ([`legal/politica-de-privacidad.md`](legal/politica-de-privacidad.md)); el ajuste de 05 §10 y de 06 PRX-05 sigue pendiente. |
| 05 §3.20-3.21 y §3.1 | `aceptaciones` hoy se indexa por `usuario_id`: añadir `sujeto_tipo` (`usuario`/`instalacion`) y `sujeto_id` (el `install_id` opaco) manteniendo la cadena de hashes y sin IP; nuevas acciones `instalacion` (primer arranque), `pago` y `aviso_renovacion_enviado`; nuevos documentos `reembolsos_bajas`, `renovacion_automatica` y `ejecucion_inmediata` con `obligatorio_en = pago`; el borrado por cuenta no cubre instalaciones: ver §7.5 (borrar instalación) y §10.9. Cambio requerido (X4/C1). |
| 09 / 13 | Pagos: edad contractual (MVP 18+, ya decidido), consumidor, devoluciones (X4; política en [`legal/politica-de-reembolsos-y-bajas.md`](legal/politica-de-reembolsos-y-bajas.md) y análisis en [22](22-politica-reembolsos-y-piratería-análisis.md); pagos y fiscal en [21](21-pagos-latam-usa-y-fiscal.md)). Menores: reembolso de lo no consumido a quien pagó, y no entran en la escala de piratería (§10.9). |
| 10 | Costos: añadir Cloud VPS, Stripe y el modelo de §6. |
| 11 §6.3, §7, LOC-07, LOC-11 | El token HTTP del MCP pasa a ámbitos y caducidad, TLS siempre y confirmación fuera de banda (MCP-02, MCP-03, MCP-09 del doc 19). `delete_project` hoy borra sin confirmar: corrección prioritaria (C4a). |

---

## 5. Dónde vive el backend y la base de datos de usuarios

### 5.1 Decisión [D]

**Ferimenty Cloud** = un servicio Rust (mismo estilo hexagonal) desplegado en **un VPS pequeño propio**. En la **Fase A es el único host** (DD-6); el VPS de IA se renta aparte solo si la Fase W se justifica (§6.8). Con **MongoDB 7/8 como replica set de un nodo** (como en 05 §0.2) y backups cifrados fuera del host (05 §11). Motivo: el VPS de IA se satura por diseño (inferencia en CPU, doc 03: «saturación casi continua»); el login y la validación de tickets no deben depender de él. El tráfico de Cloud es ligero (decenas de requests por usuario y día).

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

### 5.3 Alternativa de un solo host con el VPS de IA [ESTIMACIÓN]

**Con DD-6, la Fase A ya es un solo host (Cloud), sin VPS de IA; esta alternativa solo aplica si en la Fase W se quisiera meter Cloud dentro del VPS de IA.** Ahorra ~USD 6/mes: todo en el VPS de IA con un grupo `cgroup` reservado (2 vCPU y 2 GB) para Cloud y Mongo. Riesgo: un job que sature memoria afecta el login. Solo para el beta cerrado de Fase A/B temprana.

### 5.4 Modelo de datos de Cloud (alcance de C1; detalle en el contrato)

Convenciones de 05 (UTC, `_id` ObjectId, `v`, validadores `$jsonSchema` estrictos). Colecciones **nuevas** (las de cuentas y sesiones ya existen en 05). Equivalencias con los documentos firmados: `usuario_id` = `sub` (opaco), `ticket_id` = `tid`, `dispositivo_id` = `did`, `cnf` = SHA-256 de `clave_publica`. **[DD-1]** En las colecciones de uso (`cuotas_dia`, `ledger_uso`, `tickets`, `licencias`, `codigos_referido`, `canjes`, `recompensas`, `ciclos_referido`), `usuario_id` se lee como **`sujeto_id`** y lleva `sujeto_tipo` (`instalacion` | `cuenta`); `sub` identifica al sujeto. Las colecciones de pagos y cuentas (`suscripciones`, `derechos` premium) siempre son de cuenta. **[DD-3]** «Día» = `dia_utc`.

| Colección | Propósito | Índices clave | Retención/TTL |
|---|---|---|---|
| `suscripciones` | Espejo del estado del proveedor de pago: `usuario_id`, `proveedor` (`stripe`/`paypal`), `pais_facturacion`, `primer_cobro_en`, `stripe_customer_id`, `stripe_subscription_id`, `paypal_subscription_id?` (solo si se activa PayPal), `estado`, `plan` (`mensual`/`anual`), `moneda` (`USD`/`MXN`), `periodo_fin`, `cancela_al_final`, `gracia_hasta`, `huella_tarjeta_hmac` | único `{usuario_id}` (una suscripción activa por cuenta); único `{proveedor, stripe_subscription_id}` | mientras exista la cuenta |
| `derechos` | Instantánea calculada: `plan_efectivo`, `esfuerzo_max`, `premium_hasta`, `fuentes[]`, `videos_extra`, `version` | único `{usuario_id}` | cuenta |
| `eventos_pago` | Idempotencia de webhooks: `proveedor`, `evento_id` (el `stripe_event_id` o el id del evento de PayPal), `tipo`, `recibido_en`, `estado`, `resultado` | único `{proveedor, evento_id}` | TTL 400 días |
| `cuotas_dia` | Contador por día UTC: `{sujeto_id, dia_utc}`, `videos`, `regen`, `creditos_web` | único `{sujeto_id, dia_utc}` | TTL 40 días |
| `ledger_uso` | Libro append-only: `tipo` (`ticket_emitido`, `ticket_completado`, `ticket_anulado`, `regen`, `bono`, `ajuste`), `ticket_id`, `idem`, `instante`, `dia_utc`, `modo`, `esfuerzo`, `creditos` | único `{usuario_id, idem}`; `{usuario_id, instante}` | TTL 400 días |
| `tickets` | `ticket_id` (= `tid` de `FTK1`), `usuario_id` (= `sub`), `dispositivo_id` (= `did`), `tipo` (`video`/`regen`), `padre_ticket_id?` (de `regen`), `proyecto_ref`, `esfuerzo`, `modo`, `build_id`, `estado` (§7.4), `emitido_en`, `expira_en`, `llave_entregada_en`, `huella_ensamblado?`, `completado_en?` | único `{ticket_id}`; `{usuario_id, estado}` | TTL 35 días tras cierre |
| `dispositivos` | `dispositivo_id`, `usuario_id`, `clave_publica` (Ed25519, firma de peticiones), `clave_cifrado` (X25519, sellado de llaves), `creado_en`, `ultimo_uso_dia`, `build_id`, `banderas` (máscara RE-17), `revocado` | `{usuario_id}`; único `{clave_publica_hash}` | cuenta; premium: máx. 3 activos (S9); el gratis anónimo es 1 instalación = 1 dispositivo (DD-1) |
| `instalaciones` | **[DD-1]** Derecho anónimo: `install_id` (= `sub` con `sujeto_tipo = instalacion`), `clave_publica_hash`, `creado_en`, `ultimo_uso_dia`, `build_id`, `banderas_integridad` (máscara de bits, DD-10; `integridad_ok` derivado), `aceptacion_id`, `cuenta_id?` (si se vincula a una cuenta premium), `estado` (`activa`/`eliminada`/`revocada`) | único `{install_id}`; único `{clave_publica_hash}` | borrado tras 13 meses sin uso [D, propuesta] |
| `lista_registro` | **[DD-6]** Lista de registro anticipado: `correo`, `estado` (`pendiente`/`confirmado`/`baja`), `token_confirmacion_hash`, `consentimiento` `{texto_version, sha256, en}`, `creado_en`, `confirmado_en`; sin otros datos | único `{correo}`; `{estado}` | pendiente: TTL 48 h; el resto, §10.8 |
| `licencias` | Registro de `FRL1` emitidas: `jti`, `sujeto_id`, `dispositivo_id`, `kid`, `iat`, `exp`, `tipo` (`corto`/`lease`), `rev_epoch`, `revocada` | único `{jti}`; `{usuario_id, dispositivo_id}` | TTL 60 días tras `exp` |
| `revocaciones` | Lista firmada de revocación: `rev_epoch`, `tipo` (`jti`/`did`/`kid`/`build`), `valor`, `motivo`, `creado_en` | `{rev_epoch}` | permanente |
| `codigos_referido` | Uno por cuenta: `codigo`, `usuario_id`, `creado_en`, `activo` | único `{codigo}`; único `{usuario_id}` | cuenta |
| `canjes` | `invitado_id`, `codigo`, `dueno_id`, `tipo` (`P`/`F`), `estado` (§8.4), `elegible_en`, `recompensa_invitado`, `recompensa_dueno`, `hash_senal` | único `{invitado_id, tipo}` (una vez en la vida por tipo) | cuenta + 13 meses |
| `recompensas` | `usuario_id`, `tipo` (`pase_dia`, `dias_premium`, `videos_extra`, `cupon_30`, `cupon_40`), `cantidad`, `estado` (`pendiente`/`activa`/`usada`/`caducada`), `caduca_en`, `origen_canje_ids[]` | `{usuario_id, estado}` | TTL 90 d tras cierre |
| `ciclos_referido` | Conteo del dueño premium: `usuario_id`, `ciclo`, `canjes_elegibles[]`, `cupon_id?` | único `{usuario_id, ciclo}` | 13 meses |
| `senales_tmp` | Contadores efímeros por hash de IP (§10.1), incluidas las nuevas instalaciones por día (§7.5) | único `{clave}` | **TTL 24 h (login) / 7 d (referidos)** |
| `llaves_servicio` | Registro de `kid` públicos de firma (licencias y tickets), llave de **actualizaciones** (distinta), fechas de rotación, llaves de bundles (cifradas) | único `{kid}` | permanente |
| `bundles_activos` | Metadatos de bundles cifrados: versión, hash, `esfuerzo_min` (P1: `low`; P1-premium: `high`), `kid_llave` | único `{version}` | permanente |
| `reembolsos` | **[doc 22, §10.9]** `usuario_id`, `pago_ref`, `tipo` (`garantia_7d`, `discrecional_anual`, `legal`, `falla`, `menor`), `monto_minor`, `moneda`, `penalizacion_pct` (0 salvo `discrecional_anual`), `pais_facturacion` (código de país, nunca IP), `huella_tarjeta_hmac`, `install_id?`, `motivo_codigo`, `decidido_por`, `creado_en` | `{usuario_id, creado_en}`; `{huella_tarjeta_hmac, tipo}` (un reembolso de garantía por método de pago) | plazo fiscal y contable [POR COMPLETAR: contador, [J]] |
| `bajas` | **[doc 22, §10.9]** Escala de piratería: `sujeto_tipo`, `sujeto_id`, `nivel` (0-3), `conductas[]` (códigos a-h de la política), `senales[]` (código y clase: `uso`, `integridad`, `referidos`, `pago`), `estado` (`aviso`/`suspendida`/`baja`/`apelada`/`revertida`), `revisor`, `aviso_en`, `corregir_hasta`, `apelacion_hasta`, `apelacion_resultado`, `creado_en` | `{sujeto_id, estado}` | 24 meses tras la baja, o antes si la apelación prospera [D, [J]] |
| `lista_antifraude` | **[doc 22, §10.9]** `hmac_correo?`, `hmac_install_id?`, `hmac_huella_pago?`, `motivo_codigo`, `creado_en`, `expira_en`; sin IP | único por cada HMAC presente; TTL 0 sobre `expira_en` | **24 meses** [D, [J]] |

Validación: `$jsonSchema` por colección con enumeraciones cerradas de estado; el dominio Rust valida de nuevo. Los contadores se actualizan con `findOneAndUpdate` condicional y `$inc` (05 §6.3, sin transacción): p. ej. `cuotas_dia` solo incrementa `videos` si `videos < tope_efectivo`. Las operaciones multi-documento (canje que crea recompensas y actualiza el ciclo) usan transacción en el replica set.

---

## 6. Economía unitaria

### 6.1 Comisiones de la pasarela

Todas **[VERIFICADO stripe.com/{mx,us,ie}/pricing, 2026-11-19]** salvo lo marcado. Dependen del **país de la cuenta de Stripe del dueño (Q1)**; por eso se muestran tres cuentas posibles. **Cuenta recomendada: México** ([21](21-pagos-latam-usa-y-fiscal.md) §2.1-2.2); las de EE. UU. e Irlanda se conservan como comparación.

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

Notas: (1) las comisiones de Radar, Billing y Tax en México excluyen IVA; el IVA sobre las comisiones de Stripe México es probable pero no verificado hoy [PREVIO] y se modela como 16 % sobre comisiones. (2) El cobro mínimo viene de docs.stripe.com/currencies [VERIFICADO, 2026-11-19]; las suscripciones admiten cobros de importe cero por cupones, pero los importes distintos de cero deben superar el mínimo: 40 % de 1.99 = 1.19, válido. (3) Si Stripe devuelve o no sus comisiones en un reembolso no está verificado [PREVIO: no las devuelve]; Quedó **verificado** en [22](22-politica-reembolsos-y-piratería-análisis.md) §4.2 [VERIFICADO docs.stripe.com/refunds, 2026-11-20]: Stripe **no devuelve** las comisiones del cobro original (las anulaciones inmediatas sí); la política está en [`legal/politica-de-reembolsos-y-bajas.md`](legal/politica-de-reembolsos-y-bajas.md). (4) **PayPal México:** la tarifa publicada está en disputa entre fuentes (3.95 % + MXN 4.00 en la página oficial MX vista por el buscador, frente a 3.40 % nacional y 4.40 % + tarifa fija internacional en el PDF es-MX del 2026-05-28): **no verificado**, confirmar en la cuenta ([21](21-pagos-latam-usa-y-fiscal.md) §1.1). (5) **OXXO no admite recurrencia** (solo pago único del anual, 4 % + MXN 3.00); **SPEI y MSI en Billing: no verificado**, tratarlos como pago único hasta confirmar con Stripe.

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

### 6.1b Neto por cobro con la cuenta mexicana (USD)

Cálculo de [21](21-pagos-latam-usa-y-fiscal.md) §1.2-§1.3: tipo de cambio 18 MXN/USD y **IVA 16 % sobre las comisiones** (supuesto prudente) **[ESTIMACIÓN]**; las tarifas de Stripe están **[VERIFICADO]** (§6.1) y las de PayPal micropagos **[VERIFICADO paypalobjects.com es-MX, 2026-05-28]**; «PayPal estándar» tiene la contradicción de la nota 4.

| Opción | USD 1.99, tarjeta MX | USD 1.99, tarjeta EE. UU. o LATAM | USD 14.99, tarjeta MX | USD 14.99, tarjeta EE. UU. o LATAM |
|---|---|---|---|---|
| **Stripe México** | 1.70 (14.7 %) | 1.64 (17.6 %) | 14.05 (6.3 %) | 13.61 (9.2 %) |
| **PayPal micropagos** (conversión 4 %; se solicita) | **1.84 (7.6 %)** | **1.73 (13.3 %)** | 14.09 (6.0 %) | 13.38 (10.8 %) |
| PayPal estándar (conversión 4 %) | 1.64 | 1.46 | 14.05 | 13.28 |
| MoR clásico (Paddle, Polar) | 1.39 (30 %) | 1.39 | 13.74 | 13.74 |
| Stripe + Managed Payments (+3.5 %) | 1.60 | 1.56 | ~13.5 | ~13.1 |
| Tienda (15 %) | 1.69 | 1.69 | 12.74 | 12.74 |

Lectura: a USD 1.99 el orden es micropagos de PayPal > Stripe > tienda > MoR clásico; a USD 14.99 las diferencias se reducen a 6-11 %. PayPal micropagos exige **solicitarlos** («contáctenos», aprobación previa), se aplican a **todos** los cobros comerciales de la cuenta y su ventaja se pierde sobre ~USD 10-12 de ticket promedio; PayPal no sustituye a Stripe (menos pagantes LATAM con saldo PayPal, retenciones y disputas más severas) **[ESTIMACIÓN]**. Mercado Pago queda descartado como pasarela LATAM (cuentas por país). **Estas cifras no incluyen impuestos de venta/IVA ni el ISR del dueño.**

**Alta fiscal (Q1):** cobrar por internet genera ingresos que declarar con Stripe o con PayPal; para Stripe México basta una **persona física con actividad empresarial (RFC)**, con el nombre legal idéntico al del RFC, una CLABE de cuenta en MXN y domicilio en México; la persona moral **no** es obligatoria **[VERIFICADO support.stripe.com, 2026-11-19]**. Régimen (RESICO u otro), IVA en exportación de servicios, CFDI, tratamiento de referidos y reembolsos, y obligaciones en otros países: **8 preguntas para un contador** en [21](21-pagos-latam-usa-y-fiscal.md) §2.5, sin responder aquí (no es asesoría fiscal).

### 6.2 Alternativas

| Opción | Costo en USD 1.99 | Costo en USD 14.99 | Comentario |
|---|---|---|---|
| **Stripe directo (cuenta México)** | ~15-18 % con IVA sobre comisiones (§6.1b) | ~6-9 % | El dueño es responsable de impuestos (IVA/ventas) y facturación. **Elegida** [D]. |
| **PayPal micropagos** (segundo método) | **~8-13 %** (§6.1b) | ~6-11 % | Hay que **solicitarlos** y PayPal los aprueba caso por caso; retenciones y disputas más severas. Se activa solo si aprueban y el saldo no se retiene [D]. |
| Paddle (MoR) | 5 % + USD 0.50 = **30 %** [VERIFICADO paddle.com/pricing, 2026-11-19] | 8.3 % | Gestiona impuestos. **Bajo USD 10 exige contactar** para precio a medida. Opción si Q1 revela que el dueño no puede gestionar impuestos. |
| **Stripe Managed Payments** (MoR de Stripe) | +3.5 % sobre las comisiones de Stripe (~21-22 %) [VERIFICADO stripe.com/managed-payments, 2026-11-19, extracto de búsqueda] | ~9-10 % | **Plan B fiscal**: impuestos indirectos en 75+ países. **No verificado** que una cuenta mexicana sea elegible ni qué países cubre; no incluye PayPal. Es el destino que Stripe ofrece a Lemon Squeezy ([21](21-pagos-latam-usa-y-fiscal.md) §1.1). |
| Polar (MoR) | Starter 5 % + USD 0.50 (**30 %**) + 1.5 % tarjetas no EE. UU. + comisiones de pago de Stripe (USD 2/mes con retiros activos, 0.25 % + USD 0.25 por retiro); Pro (USD 20/mes) 3.8 % + 0.40; disputa USD 15 [VERIFICADO polar.sh/docs/merchant-of-record/fees, 2026-11-19] | ~8-9 % | México figura en la lista de países de retiro (según la página de países; confirmar en soporte). |
| Lemon Squeezy | 5 % + USD 0.50 [VERIFICADO lemonsqueezy.com/pricing, 2026-11-19] | 8.3 % | **Descartado: no admite altas desde 2026-11-16 y deja de procesar el 2027-03-31** (la propia página y fuentes secundarias coherentes entre sí). |
| Regalar tiempo (días premium) | Costo en efectivo 0 | 0 | Solo cuesta cómputo web en Fase B y reduce urgencia de pago; es la palanca de referidos (§8). |
| Paquetes prepago (p. ej. 3 meses) | Una tarifa fija en vez de tres | | Se descarta en el MVP: el anual ya diluye la tarifa fija. Revisar con datos (S16). |

Conclusión [D]: **Stripe México como principal, con PayPal micropagos como segundo método una vez que Stripe funcione, y el plan anual como ancla sin esconder el mensual** (la tarifa fija pesa ~1 % en el anual y ~8-10 % en el mensual; una conversión mayor del mensual puede valer más que un anual poco elegido). Los MoR (incluido Managed Payments) son un plan B fiscal. Si Stripe no acepta la cuenta: reintentar con RFC y nombre exactos y descripción clara del producto, escribir a soporte, abrir PayPal con micropagos como único método temporal (neto 1.46-1.54 sin ellos), Polar con el anual como oferta principal, o tiendas (15 %); Stripe vía entidad estadounidense solo con asesoría transfronteriza ([21](21-pagos-latam-usa-y-fiscal.md) §3).

### 6.3 Costos fijos

| Concepto | Fase A (un solo host Cloud + app local) | Fase B = Fase W (+ VPS de IA, §6.8) | Fuente |
|---|---|---|---|
| Cloud VPS pequeño | ~EUR 5 | ~EUR 5 | [ESTIMACIÓN]; 10 §1.1 no lista planes pequeños, verificar al comprar |
| VPS de IA (CX53 o similar) | 0 | ~EUR 30-41 (ref. 40 EUR todo incluido) | 10 §3.1, fuente secundaria 2026-11-17 |
| Backup externo | incluido en la referencia de 10 | ~EUR 3.2 (ya dentro de los 40) | 10 §3.1 |
| Dominio | ~EUR 1.25 | ~EUR 1.25 | [ESTIMACIÓN] (10) |
| Correo | 0 | 0 | Resend gratis: **100 correos/día y 3000/mes** [VERIFICADO resend.com/pricing, 2026-11-19]; con A2F en cada login el límite diario se cruza con ~50 inicios de sesión/día: respaldo de 10 §4.5 o Pro (USD 20/mes, 50 000) |
| CAPTCHA | 0 | 0 | Turnstile Free: gratis, 20 widgets, sin tope de verificaciones indicado [VERIFICADO developers.cloudflare.com/turnstile/plans, 2026-11-19] |
| Stripe: cuota fija mensual | 0 (pago por uso; sin Radar de plan) | 0 | [VERIFICADO] |
| **Total base** (EUR 1 = USD 1.15) | **≈ USD 7.2/mes** | **≈ USD 53.2/mes** | [ESTIMACIÓN] |
| Apple Developer Program (**DD-9: antes del primer cobro**; no se paga mientras la app sea gratis) | 8.25 (USD 99/año) | 8.25 | [VERIFICADO developer.apple.com, 2026-11-19; [21](21-pagos-latam-usa-y-fiscal.md) §4.1] |
| Windows: Microsoft Store (MSIX) o certificado OV | Store 0; OV ~9.58 (~USD 115/año con Certum, secundaria; 100-300 según proveedor) | igual | [21](21-pagos-latam-usa-y-fiscal.md) §4.1; el OV solo si hay ventas directas de `.exe` |
| Contador (**opcional**, supuesto sin base) | ~30 (MXN 540) | ~30 | [ESTIMACIÓN] [21](21-pagos-latam-usa-y-fiscal.md) §5; se paga aunque solo se use PayPal |
| **Total con firma y contador** | 7.2 + 8.25 = **15.45** (Apple + Store); **25.03** (Apple + OV); **55.03** (+ contador) | 53.2 + 8.25 = **61.45**; con contador **91.45** | [ESTIMACIÓN] |

### 6.4 Costo marginal por usuario según modo

| Modo | Cómputo | Costo marginal | Nota |
|---|---|---|---|
| App local + MCP | El equipo del usuario | **≈ 0** (solo ~decenas de peticiones al día a Cloud) | Premium «ilimitado» es gratis de servir |
| Web (Fase B) | VPS de IA | `F / videos_mes` ≈ EUR 0.02-0.03 por video (10 §3.2, [ESTIMACIÓN] con 3-6 videos/hora de 03 y 50 % de utilización, 1400-2100 videos/mes por VPS) | Un video de 60 s ocupa ~10-20 min de servidor (60/6 a 60/3) |
| Web, esfuerzo | `low` 1, `medium` 1.5, `high` 2 créditos (S12) | | Estimado de 14-17 min de LLM por escenas más 1.8 / 8 / 16.5 min de guion en Mac M1 (GUION-ESFUERZO, 15: N10 tardó 2508 s) |

### 6.5 Neto por pagante y punto de equilibrio

Neto mensual por pagante con la **cuenta mexicana** ([21](21-pagos-latam-usa-y-fiscal.md) §5; mezcla de tarjetas 25 % México / 50 % EE. UU. / 25 % otros LATAM, 70 % mensual con netos 1.70 y 1.64, 30 % anual con 14.05 y 13.61): **1.50** (el cálculo anterior usaba cuenta de EE. UU. con tarjeta internacional: 1.45); menos reembolsos y disputas (≈ 0.10) y variable (correo, uso web medio ≈ 0.08): **c ≈ USD 1.32 por pagante-mes** (antes 1.27) [ESTIMACIÓN]. Con la política de reembolsos de 7 días ([22](22-politica-reembolsos-y-piratería-análisis.md) §5.3, 8 % de descontentos en la primera semana: hipótesis sin datos) el reembolso medio cuesta ≈ 0.13 por pagante nuevo, del orden del 0.10 supuesto. **El plan anual da flujo de caja y menos disputas, no margen por pagante** (por mes rinde ≈ 1.13-1.17 frente a 1.64-1.70 del mensual: con 50 % anual c baja a ≈ 1.22). Si PayPal micropagos se aprueba y se desvía la mitad de los pagantes, c sube ~0.05-0.07.

`Equilibrio N* = ceil(F / c)`, con los costos de §6.3 (el contador es opcional y la firma está en decisión, CA-7):

| Escenario de costos fijos | F (USD/mes) | Equilibrio Fase A |
|---|---|---|
| Solo Cloud: sin firma ni contador (el «6 pagantes» anterior) | 7.2 | **6** (5.5) |
| + contador | 37.2 | **29** |
| + Apple Developer, Windows por Microsoft Store | 15.45 | **12** |
| + Apple Developer y certificado OV en vez de Store | 25.03 | **19** |
| + Apple + Store + contador | 45.45 | **35** |
| + Apple + OV + contador | 55.03 | **42** |

Fase W (F = 53.2 sin firma ni contador): **41** pagantes; con Apple Developer (61.45) **47**; con Apple y contador (91.45) **70**. **El equilibrio de referencia del plan pasa a 12 pagantes** (Apple + Store, el escenario que recomienda el [21](21-pagos-latam-usa-y-fiscal.md)); **6 solo vale si el dueño no firma ni paga contador** (DD-9, Q1). Sensibilidad en Fase W: a USD 2.49 el neto mensual con tarjeta de EE. UU. pasa de 1.64 a ≈ 2.10, c sube a ≈ 1.64 (70 % mensual) y el equilibrio baja a ≈ 33 pagantes sin firma (fórmula de [21](21-pagos-latam-usa-y-fiscal.md) §1.2) [ESTIMACIÓN].

### 6.6 Tope de «uso justo» en la web y cómo comunicarlo

El peor caso de un premium en web: 40 créditos × EUR 0.024 × 1.15 ≈ **USD 1.10**, por debajo del neto (1.32). Con 60 créditos serían USD 1.66 y se perdería dinero con cada usuario intensivo. Decisión [D]: **40 créditos/mes**, ventana mensual desde la fecha de renovación, sin acumulación, más el mecanismo dinámico de 10 §3.5 (si el sistema está ocioso, no se corta al usuario honesto). Comunicación: «uso creativo generoso en la nube» y «sin tope en tu app local» (§3.2). Al agotarse: sugerir la app local o, en el futuro, un paquete de créditos (S16). El tope se mide con el ledger (créditos) y el aviso sale al 80 %.

### 6.7 Escenarios

Supuestos: c = 1.32 (§6.5), 30 % de pagantes anuales, tarjeta internacional en parte. Fila de referidos: la proporción de pagantes que gana un cupón (30 %: 0.60 USD; 40 %: 0.80; mezcla 0.65) cada 3 meses. Margen = ingreso neto − cupones − costo fijo (sin contador). **[ESTIMACIÓN: todas las conversiones son hipótesis, no medidas.]**

| Registrados | Conversión | Pagantes | Aporte neto/mes | Cupones (25 % ganan) | Margen Fase A (F=7.2) | Margen Fase A + Apple + Store (F=15.45) | Margen Fase B (F=53.2) |
|---|---|---|---|---|---|---|---|
| 20 | 10 % | 2 | 2.6 | 0.1 | **-4.7** | -12.9 | -50.7 |
| 50 | 6 % | 3 | 4.0 | 0.2 | **-3.4** | -11.7 | -49.4 |
| 50 | 10 % | 5 | 6.6 | 0.3 | -0.9 | -9.2 | -46.9 |
| 200 | 3 % | 6 | 7.9 | 0.3 | **+0.4** | -7.8 | -45.6 |
| 200 | 6 % | 12 | 15.8 | 0.7 | **+7.9** | -0.3 | -38.1 |
| 200 | 10 % | 20 | 26.4 | 1.1 | +18.1 | +9.9 | -27.9 |
| 1000 | 3 % | 30 | 39.6 | 1.6 | +30.8 | +22.6 | **-15.2** |
| 1000 | 6 % | 60 | 79.2 | 3.2 | +68.8 | +60.6 | **+22.8** |
| 1000 | 10 % | 100 | 132.0 | 5.4 | +119.4 | +111.2 | +73.4 |

Lectura honesta: con USD 1.99 el negocio sostiene la Fase A pura con ~200 registrados (6 pagantes) y, con firma de macOS, con ~200 registrados al 6 % (12 pagantes); la Fase B (web con IA integrada) solo se sostiene con ~1000 registrados y 5-6 % de conversión. **Por eso el VPS de IA no se renta hasta cumplir el umbral de §6.8** (lista de registro con ≥ 40 de los 50 cupos confirmados y ≥ 25 pagantes sostenidos dos meses) [D, S17 sustituido por DD-6]. Hasta entonces la web es una página de producto y descarga de la app local.

Costo esperado de la generosidad: **días regalados** (3 días premium al invitado, pase de 1 día al dueño): efectivo 0; en web cuestan créditos de servidor (los días de regalo dan un tope de 3 créditos/día en la nube, S13). **Cupones**: máximo 4 por cuenta por año (S21): costo máximo por referente 4 × 0.80 = **USD 3.20/año**, comparado con un neto anual de 15-17 por referente. Un fraude de cinco cuentas falsas por un cupón de 0.60 es antieconómico para el atacante incluso sin controles; el riesgo real es el abuso de cómputo web, que se acota por el tope de 3 créditos/día.

### 6.8 Fase W (web con IA integrada) y umbral para rentar el VPS [DD-6]

**Fase A (ahora).** Un solo host pequeño «Ferimenty Cloud»: cuentas premium, licencias, tickets, Stripe, referidos, página de información y lista de registro anticipado. Costo fijo ≈ USD 7.2/mes (§6.3) y equilibrio en 6 pagantes sin firma ni contador (12 con Apple Developer y Microsoft Store, §6.5). No hay VPS de IA.

**W0, lista de registro anticipado (dentro de la Fase A).** Página o pestaña de información de Ferimenty con un formulario que recoge **solo correo + consentimiento** (texto versionado con hash, como en 05 §3.21). Doble confirmación por Resend: correo 1 con enlace de confirmación (caduca a las 48 h y libera el cupo), sin otros datos. **Cupo: los primeros 50 registrados confirmados.** Al llenarse se muestra «cupo lleno» y se cuenta, en un contador agregado sin datos personales, cuántas visitas ven ese aviso (señal de demanda sin guardar más correos). El anti-abuso del formulario usa el hash de IP de 24 h (§10.1). Baja con un enlace en cada correo. Retención y base de privacidad: §10.8. Tarea **W1**.

**W2, piloto web (solo si se cumple el umbral).** Se renta el VPS de IA y se abre el acceso **solo a los 50 registrados, con un máximo de 10 usuarios activos a la vez** (activo = sesión con trabajo en cola o ejecución en los últimos 15 minutos [D]; el resto espera en cola con ETA, CUO-01). Justificación de 10: un VPS rinde 3-6 videos/hora (03) y 1400-2100 videos/mes al 50 % de utilización (10 §3.2) [ESTIMACIÓN], es decir ~47-70 al día; 10 usuarios con el tope de 6 videos/día son 60 al día, al límite de esa capacidad.

**Planes web: resolución numérica propuesta de CA-6** (precios y topes por confirmar, Q20). **Ambos planes llevan tope mensual de créditos**; el tope diario del limitado solo frena ráfagas.

| | **Web limitado** | **Web ilimitado (uso justo) = Premium** |
|---|---|---|
| Precio | **USD 1.49/mes** (sin plan anual) [D, propuesta]: es el mínimo viable por la tarifa fija (§6.1) | USD 1.99/mes o 14.99/año (MXN 35/269 con tarjeta mexicana) |
| Tope mensual | **20 créditos** (≈ 20 videos `low`, 13 `medium` o 10 `high`) | **40 créditos** (§6.6) |
| Tope diario | 6 videos por día UTC (ejemplo del dueño), dentro del mensual | Sin tope diario fijo |
| Prioridad | Baja | Normal |
| Peor caso de costo (créditos × EUR 0.024 × 1.15 = USD 0.0276 por crédito) | 20 × 0.0276 = **USD 0.55** | 40 × 0.0276 = **USD 1.10** |
| Neto del cobro (cuenta México, tarjeta de EE. UU.; fórmula de [21](21-pagos-latam-usa-y-fiscal.md) §1.2) | ≈ USD 1.18 | ≈ 1.50 mezclado (§6.5) |
| Margen en el peor caso, tras 0.10 de reembolsos | ≈ **USD 0.5** | ≈ **USD 0.3** |

**Sin tope mensual**, 6 videos al día durante 30 días son 180 créditos ≈ **USD 4.97** de peor caso (4.5 veces el del ilimitado): el «limitado» costaría más que el «ilimitado».

Opciones para el dueño (Q20):
- **A (recomendada, la de la tabla):** dos planes, ambos con tope mensual; el limitado a USD 1.49 con 20 créditos.
- **B:** un solo plan web de pago (el Premium de 40 créditos) y el gratis de 1 video/día; sin plan a USD 1.49, que cede USD 0.50 por pagante y fragmenta la oferta.
- **C:** limitado con 6 videos/día literales (180 créditos/mes) a **≥ USD 5.99** (neto ≈ 5.32, margen en el peor caso ≈ 0.25): un plan «limitado» que cuesta tres veces el Premium, poco coherente.

La capacidad no es el límite: 10 usuarios activos con 40 créditos al mes son ≤ 400 créditos, muy por debajo de los 1400-2100 videos/mes de un VPS (10 §3.2); el límite es el costo. El gratis web conserva 1 video/día con prioridad baja (S11).

**Umbral para rentar el VPS [D, ESTIMACIÓN]: se cumplen A y B.**
- **A. ≥ 40 de los 50 cupos confirmados** (80 %) en los 60 días siguientes a publicar la lista: demanda real, con doble confirmación.
- **B. ≥ 25 pagantes sostenidos durante dos meses** (S17, que se conserva): aporte neto 25 × 1.32 = USD 33.0 al mes frente al costo fijo de la Fase W de USD 53.2 (§6.3): cubre ~62 % y deja un déficit de ≈ USD 20.2 al mes, ≈ USD 61 en tres meses de piloto.
- **Por qué no basta la lista:** 50 registrados con conversión de 3-10 % (hipótesis, S25) son 2-5 pagantes y no pagan el VPS; este lo sostienen los pagantes de la app local. **Por qué 25 y no 41-47:** 41 (sin firma) o 47 (con Apple Developer) es el equilibrio de la Fase W (§6.5) y exigirlo retrasa la web; 25 acota la pérdida del piloto. Revisión a los 3 meses del piloto contra ese equilibrio; si la tendencia no lo alcanza, se devuelve el VPS (verificar permanencia mínima del proveedor, 10 §3.1). La alternativa conservadora es exigir el equilibrio (41-47, según CA-7).
- La regla antigua «lista de espera ≥ 400» (S17) queda sin efecto: con cupo de 50 la lista no puede medir ese umbral.

---

## 7. Cuotas, derechos y tickets

### 7.1 Reglas del motor de cuotas (dominio puro, tarea C2)

| ID | Regla |
|---|---|
| Q-01 | Sin derecho premium vigente, máximo **4 videos** por día de cuota **UTC** y por sujeto (`install_id` o cuenta; suma de local, MCP y web). |
| Q-02 | El video se **cuenta al emitir el ticket**, no al terminar (evita iniciar muchos en paralelo). Un ticket anulado por fallo del sistema devuelve la unidad (§7.4). |
| Q-03 | El gratis solo obtiene tickets de `esfuerzo` `low`/`medium`; `high` requiere derecho `esfuerzo_max = high`. |
| Q-04 | Regeneración: 6 por video (por ticket) y 20 por día para gratis; premium libre con tope técnico 100 por video. Cada regeneración es un ticket `regen` hijo del ticket de video. |
| Q-05 | Días premium (referidos, pase de día) y suscripción se combinan por **unión**, no por suma: `premium_hasta = max(fuentes)`. |
| Q-06 | `videos_extra` (free-code, 2 al invitado) se consumen **después** de agotar los 4 del día; caducan a los 30 días; no se pueden usar con `high`. |
| Q-07 | En web, premium consume créditos (`low` 1, `medium` 1.5, `high` 2) con tope 40 por periodo; en días de regalo, 3 créditos/día. |
| Q-08 | Concurrencia: máximo 1 trabajo web activo + 2 en cola (06 CUO-01); en local, 1 ticket de video activo por dispositivo. |
| Q-10 | **[DD-1]** Tope de **5 altas nuevas de instalación por hash de IP y día UTC** [D, calibrable]; la 6.ª recibe 429 hasta el día siguiente. No afecta a instalaciones ya registradas. |
| Q-11 | **[DD-2]** El premium con lease vigente puede generar sin conexión sin ticket por video; deja recibos locales encadenados (§9.7bis). Con conexión sigue pidiendo ticket. |
| Q-09 | El tope efectivo del día se calcula en servidor con `derechos` vigentes al instante del ticket; un cambio de plan a mitad de día aplica desde ese instante, sin devolver ni quitar usos ya contados. |

### 7.2 Definición del «día» [DD-3: UTC]

Día de cuota = fecha calendario **UTC**, calculada con el **reloj del servidor** (nunca el del dispositivo; sincronía NTP según 06 LOG-05). Se elimina la zona horaria declarada de la cuenta y la regla de cambio de zona cada 30 días: con instalaciones anónimas no hay cuenta donde declararla. El reinicio es a las 00:00 UTC para todos; la app muestra esa hora convertida a la zona del sistema (la claim `zona` de la licencia solo sirve para presentarla). Efecto: para usuarios de América el reinicio cae por la tarde o la noche, y no hay días de 23 o 25 h. El pase de día y los períodos de crédito web se miden en días UTC.

### 7.3 Qué se gestiona en servidor y qué queda local

| Dato | Dónde | Por qué |
|---|---|---|
| Contador de videos y regeneraciones del día | **Servidor** (`cuotas_dia`, `ledger_uso`) | Un contador local es editable (archivo, SQLite, memoria). Una IA ayuda a parchearlo en minutos. |
| Tickets, canjes, cupones, recompensas | **Servidor** | Dinero y fraude |
| Vigencia de suscripción | **Servidor** (Stripe → webhooks) | Fuente de verdad |
| Licencia firmada (copia) | Local, solo lectura | Muestra estado sin conexión; la autoridad sigue en el servidor |
| Proyectos, guiones, PNG, MP4 | Local (o VPS de IA en web) | Contenido del usuario; no es política de negocio |
| Cuántos videos «ya generó» para mostrar en la UI | Local, **derivado** de la respuesta del servidor | Solo presentación; no se usa para decidir |
| Llaves privadas de dispositivo e `install_id` | Local (llavero del sistema) | Prueba de posesión; las claves no se suben; el `install_id` es aleatorio, no deriva de hardware |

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

Notas: (a) reclamar «fallo» manualmente no devuelve el uso salvo diagnóstico verificable (firma del módulo de captura/ensamblado con el `ticket_id`); tope de 2 anulaciones por día. (b) Un ticket expirado tras activarse cuenta como usado: el contenido ya se descifró. (c) Cada regeneración usa un ticket `regen` ligado al de video. (d) Endpoints: `POST /v1/tickets`, `POST /v1/tickets/{tid}/activar` y `POST /v1/tickets/{tid}/completar`. (e) Los TTL de 6 h y 12 h están en discusión `[CA-4]` (los tickets prefirmados de 72 h desaparecen con DD-2); el momento de emitir el ticket del proyecto, en `[CA-1]`.

### 7.5 Derecho anónimo por instalación [DD-1]

El plan gratis no exige cuenta. El sujeto de la licencia, las cuotas y la aceptación de términos es la **instalación**.

```mermaid
sequenceDiagram
  participant U as Usuario
  participant A as App local
  participant C as Ferimenty Cloud
  U->>A: Primer arranque: ve y acepta terminos (version y hash) y declara 18+
  A->>A: genera install_id (128 bits al azar) y pares de claves; los guarda en el almacen seguro
  A->>C: POST /v1/instalaciones (install_id, claves publicas, aceptacion, build_id, prueba de trabajo), firmado
  C->>C: valida prueba de trabajo, tope por hash de IP, version minima y build
  C->>C: crea instalaciones y aceptaciones (sujeto instalacion)
  C-->>A: FRL1 gratis firmada (sub = install_id, 48 h)
  A->>C: tickets por install_id; cuota por dia UTC en el servidor
```

**Reglas** [D salvo indicación]:
1. `install_id`: 128 bits de un generador criptográfico, en Keychain / Credential Manager / Secret Service (LIC-02). No se deriva de MAC, serie, disco ni ningún identificador de hardware.
2. Alta idempotente: reenviar el mismo `install_id` con la misma clave devuelve la misma licencia; con otra clave se rechaza.
3. La aceptación del primer arranque se inserta en `aceptaciones` con `sujeto_tipo = instalacion` y `sujeto_id = install_id` (texto exacto: versión + hash SHA-256, fecha UTC; sin IP). Es la prueba de que esa instalación aceptó ese texto.
4. Cuotas, tickets, canjes y recompensas se asocian a `sujeto_id`; reglas Q-01..Q-11.
5. **Reinstalar genera un `install_id` nuevo y una cuota nueva: riesgo residual aceptado por el dueño.** El tope de Q-10 (5 altas por hash de IP y día) acota la ganancia: ≤ 20 videos gratis al día por hash de IP (5 × 4) en lugar de 4, a un costo marginal ≈ 0 en local (§6.4). Se añaden una prueba de trabajo por alta (§10.2), la atestación de versión e integridad (`build_id` allowlist, `min_version`, `banderas_integridad` e `integridad_ok`, DD-10; no es atestación de hardware) y los topes de referidos (§8.7).
6. El derecho anónimo no puede ser `high`, ni premium, ni tener más de una instalación por licencia: la 2.ª máquina es otra instalación con su propia cuota.
7. **Vincular a una cuenta:** al crear una cuenta premium desde la app, el servidor liga `instalaciones.cuenta_id`; los pases y videos extra pendientes de esa instalación pasan a la cuenta una sola vez. Se registra una aceptación nueva contra la cuenta; la de la instalación se conserva como evidencia.
8. **Borrar la instalación:** botón «Eliminar mi instalación» (petición firmada) que marca `eliminada`, borra la fila de `instalaciones`, los contadores y los canjes pendientes; se conserva solo la evidencia de aceptación durante su plazo de retención (05, [J]). Así se atienden los derechos de acceso y borrado sin identidad: la app muestra el `install_id` para pedirlos.
9. Quien instala sin conexión no puede generar: sin licencia no hay ticket. Puede abrir y editar.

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
| «Ese tipo de code» | Dos tipos: **premium-code (P)** y **free-code (F)**; el tipo lo fija el estado del dueño **al instante del canje**: P solo si tiene una **suscripción pagada** vigente (los días regalados y los pases no convierten el código en P, para evitar cadenas de farmeo) [DD-4]. Una cuenta **o instalación** canjea como máximo 1 P y 1 F en su vida (DD-4). | **Estricta:** un solo código en la vida sin importar el tipo (`regla_canje = uno_total`). Menos farmeo, menos atractivo. Interruptor de configuración (S5). |
| «Videos extra» a quién | Al **invitado** (empuja a probar, no premia al dueño por volumen). **Confirmado por el dueño (DD-4).** | Al dueño (más farmeable): descartada (S6, Q5 cerrada). |
| «Elegir el día» | El dueño recibe un **pase de día**: activa cuando quiera un día calendario premium (día de cuota local) dentro de 90 días; máximo 2 pases en inventario y 12 por año (S7). | Día fijo automático: peor experiencia. |
| «Después se suscribe» | Alguno de los 5 realiza un **primer cobro de suscripción exitoso, no reembolsado ni disputado a los 14 días** (huella de tarjeta distinta de la del dueño). | Sin ventana: abre fraude con tarjeta propia. |
| «5 personas hayan usado su código» | Cinco canjes **elegibles** (§8.3). | Contar canjes brutos: más fraude. |
| Cuándo se puede canjear | Hasta **14 días** tras crear la cuenta o registrar la instalación del invitado (S8); el correo verificado solo aplica a cuentas (el anónimo se valida con el resto de §8.7). | Sin límite: cuentas antiguas cosechan días. |
| Invitado ya premium | No puede canjear un P (no obtiene valor); sí un F. Se informa con claridad. | Sumar días: complica el motor. |
| Dueño que deja de ser premium | El código pasa a tipo F para canjes futuros; los ya canjeados conservan su recompensa. | |

### 8.3 Canje «elegible» y anti-farmeo

Un canje se registra de inmediato (el invitado recibe su recompensa al instante) pero **cuenta para el dueño solo cuando se cumplen** [DD-1]: **24 h** de antigüedad de la instalación o cuenta del invitado; **≥ 1 video completado** por ticket (prueba de uso real); invitado distinto del referente (otro `install_id`, otra clave de dispositivo, otro hash de IP y otra huella de tarjeta, §8.7); correo verificado solo si el invitado es una cuenta; no más de **2 canjes elegibles por dueño desde el mismo hash de IP en 7 días** (S18). Topes: el dueño premium gana **máximo 4 cupones al año** (S21); el dueño no premium, **máximo 2 pases en inventario y 12 al año**; un solo código activo por cuenta (rotación del código solo vía soporte). El código es una cadena de 10 caracteres base32 Crockford con dígito de control; el endpoint de canje limita a 5 intentos por hora por sujeto (cuenta o instalación) y 20 por hash de IP/día.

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
| R1 | Ana (gratis, instalación anónima) tiene el código `K7M2…`; Beto instaló hace 2 días (sin cuenta) | Beto canjea el código | Canje tipo F; Beto recibe **+2 videos extra** (caducan en 30 días); Ana recibe **1 pase de día**; el canje cuenta para Ana solo tras 24 h y 1 video completado de Beto |
| R2 | Carla (premium) con código; Dani sin premium | Dani canjea | Tipo P; Dani tiene **3 días premium** desde ahora (esfuerzo `high`, sin tope diario local) |
| R3 | Dani ya canjeó un P | Dani canjea otro P | Rechazo: «ya usaste un código de este tipo» (nunca en la vida) |
| R4 | Dani ya canjeó un P y nunca un F | Dani canjea un F de una cuenta gratis | Permitido (regla D7); con regla estricta se rechaza |
| R5 | Carla premium con 4 elegibles | Un quinto invitado se vuelve elegible | Se crea `cupon_30` pendiente |
| R6 | `cupon_30` pendiente y 8 días después un invitado paga su primera suscripción | Pasan 14 días sin devolución y faltan 3+ días para la factura de Carla | Sube a `cupon_40`; la siguiente factura mensual (1.99) cobra 1.19 |
| R7 | El invitado pagó con la misma huella de tarjeta que Carla | Se evalúa la mejora | No sube a 40 %; el canje queda marcado y va a revisión |
| R8 | Ana (gratis) activó su pase para el día 20 | Llegan las 00:00 UTC del día 21 | Se desactiva; vuelve a 4 videos/día |
| R9 | Ana generó 4 videos hoy | Pide el quinto por MCP | Servidor niega el ticket (`cuota_diaria_agotada`); el MCP devuelve un mensaje legible; no se ejecuta nada |
| R10 | Ana gratis pide `high` | Cualquier modo | Ticket negado (`esfuerzo_no_permitido`); sugerir Premium |
| R11 | Premium cancela el día 10 (periodo hasta el 28) | Día 12 | Sigue premium hasta el 28; luego gratis; el estado `cancela_al_final = true` es informativo |
| R12 | Cobro rechazado en renovación | Llega `invoice.payment_failed` | `past_due` con gracia de 3 días; después, gratis; Stripe reintenta según su configuración |
| R13 | Disputa recibida | Llega `charge.dispute.created` | Premium suspendido de inmediato, recompensas del canje relacionado congeladas, bandera de riesgo |

### 8.7 Referidos con instalaciones anónimas [DD-1, DD-4]

- **Sujetos.** Cada código pertenece a un sujeto: una instalación (free-code) o una cuenta (free-code o P según su suscripción). El canje lo hace una instalación o una cuenta; `canjes.invitado_id` guarda el `sujeto_id`.
- **Un solo canje por tipo de código por instalación o cuenta**, sin acumulación (DD-4, D7). Reinstalar permite repetirlo: riesgo aceptado (§7.5), acotado por Q-10 y los 20 canjes por hash de IP y día.
- **Recompensa del invitado** (inmediata): free-code, **2 videos extra** (caducan a los 30 días, no valen para `high`); P-code, **3 días de premium**. Es del invitado (DD-4).
- **Recompensa del referente** solo cuando el canje es **elegible**: el invitado completa **≥ 1 video** (ticket `completado`) y se verifica que **no es la misma instalación ni el mismo hash de IP** que el referente. Como la sal de referidos rota cada semana (§10.1), la comparación de hash solo es posible si ambos tienen señal en la misma semana; si no hay semana común, ese control pasa por defecto y quedan los demás (clave de dispositivo, tarjeta, 24 h, topes) [ESTIMACIÓN: control de mejor esfuerzo].
- **Dueño no premium:** 1 día de premium a elegir (pase), máx. 2 pases en inventario y 12 al año (S7) y, nuevo, **máx. 3 pases ganados por mes UTC** [D, calibrable].
- **Dueño premium:** cupón 30 % al 5.º canje elegible y 40 % si alguno de esos canjeadores luego se suscribe (cobro real, sin devolución a los 14 días, otra tarjeta; §8.2). Máx. 4 cupones al año (S21) y, nuevo, **máx. 10 canjes elegibles contados por mes UTC** [D, calibrable]. Sin acumulación de 30 y 40.
- **Pérdida por reinstalación del referente:** el código, los pases y el inventario viven en la instalación; reinstalar los pierde. La app lo avisa y sugiere crear cuenta para conservarlos (§7.5 punto 7).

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
| `sub` | `sujeto_id` opaco: `usuario_id` (premium) o `install_id` (gratis anónimo); nunca el correo |
| `sub_tipo` | `instalacion` / `cuenta` [DD-1] |
| `jti` | Id de licencia (revocable) |
| `kid` | Identificador de llave de firma |
| `cnf` | Huella SHA-256 de la clave pública del dispositivo (vinculación) |
| `plan` | `gratis`/`premium` |
| `esfuerzo_max` | `medium`/`high` |
| `premium_hasta` | Instante UTC o nulo |
| `tope_dia` | 4 / nulo |
| `regen_por_video` | 6 / 100 |
| `zona` | IANA, solo para mostrar la hora local del reinicio UTC [DD-3] |
| `iat`, `exp` | Gratis: `exp = iat + 48 h`. Premium (lease): `exp = min(premium_hasta + 3 d, iat + 35 d)` [DD-2, §9.7bis] |
| `bundle_min` | Versión mínima de activos cifrados exigida (rotación) |
| `rev_epoch` | Versión de la lista de revocación que el cliente debe tener (LIC-13) |
| `min_version` | Versión mínima del binario; `blocked_builds` viaja en la lista de revocación (RE-18) |

Reglas: la licencia **no concede nada por sí sola**: sirve para pintar la UI y para validar sin red que no se alteró. La autoridad es el ticket. Se renueva en silencio al arrancar y cada 12 h con conexión. Llaves: llave raíz Ed25519 **fuera de línea** (la custodia el dueño), que firma un conjunto de llaves de servicio (`kid`); el binario incluye la llave raíz y acepta conjuntos firmados. Rotación de la llave de servicio cada 90 días con solapamiento de 30; revocación por lista (`jti`, `dispositivo`) descargada con la licencia. Compromiso de la llave de servicio: se emite un conjunto nuevo firmado con la raíz y se sube `bundle_min`. Cada respuesta de Cloud (licencia, ticket, llave, lista de revocación, error de cuota) va **firmada con Ed25519 además de TLS** y lleva `hora_servidor` (LIC-06, LIC-08): un MITM con una CA instalada no puede falsificarla. El binario lleva solo claves públicas (la actual y la siguiente, por `kid`) y verifica con `verify_strict` (LIC-01). La clave de **actualizaciones** es distinta de la de licencias (RE-16). Custodia de la raíz: Q12.

### 9.4 Tickets de video [D]

`FTK1` = firma Ed25519 sobre `{tid, sub, did, tipo, esfuerzo, modo, proyecto_ref (hash opaco), emitido, exp, nonce, idx_ledger}`. Emisión: `POST /v1/tickets` con prueba de posesión del dispositivo (firma de la petición con la clave del dispositivo, marca de tiempo y `nonce`; ventana ±2 min; anti-replay por `nonce` en memoria con TTL), `client_request_id` para idempotencia, y transacción atómica en servidor. Un ticket vale para **un proyecto/video**; no se transfiere a otro dispositivo (`did`). En web, el `back` solicita el ticket a Cloud por mTLS en nombre del usuario autenticado. Endpoints: `POST /v1/tickets` (emitir), `POST /v1/tickets/{tid}/activar` (entrega la llave de contenido sellada al dispositivo) y `POST /v1/tickets/{tid}/completar` (huella de ensamblado). La petición añade `build_id` y `flags` (banderas RE-17, §9.11), que no entran en la firma del ticket. Caducidades: §7.4 `[CA-4]`; momento de emisión dentro del pipeline: `[CA-1]`. Con conexión, el premium sigue pidiendo ticket; sin conexión usa el lease y deja recibos locales (§9.7bis).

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

**Plan gratis (anónimo):** la `FRL1` dura **48 h** y se renueva en silencio (al arrancar y cada 12 h con conexión). La **gracia sin conexión es de 72 h desde el último `iat`** (LIC-07, MCP-22): dentro de ella se puede abrir, editar, consultar y exportar lo ya generado. **[DD-2]** El **gratis no genera sin red** (la cuota y las llaves P1 dependen del ticket); el **premium sí**, con el lease de §9.7bis, que sustituye al lote de tickets prefirmados y cierra CA-2. Gratis sin renovación en **72 h**: no se genera. La gracia no amplía derechos: solo evita cortar el trabajo en curso. **El tiempo local no autoriza nada**: cada respuesta lleva `hora_servidor`; el cliente guarda el ancla `(hora_servidor, reloj monótono)` y el máximo reloj de pared visto; un retroceso de más de 5 min o un salto sospechoso exige renovar en línea y levanta la bandera `clock_tamper` (LIC-08). Sin red, la UI y el MCP muestran el modo «lectura + edición»; nunca se falla abierto ni se borran datos.

### 9.7bis Lease premium y generación sin conexión [DD-2]

El valor del producto está en el diseño del pipeline, el LLM y los prompts; la IA la pone el usuario, así que generar sin red no cuesta cómputo de servidor. Por eso el premium puede generar sin conexión.

**Reglas** [D salvo indicación]:
1. `exp = min(premium_hasta + gracia, iat + 35 d)`. **Gracia = 3 días** (igual que `past_due`, S15). **Tope de lease = 35 días** aunque el plan sea anual (propuesta: un mes de 30 días más 5 de holgura).
2. **Renovación silenciosa** al arrancar y cada 12 h con conexión: con red, el lease siempre se acerca a 35 días desde el último contacto.
3. **Llave de lease:** junto con la `FRL1` premium, el servidor entrega la llave de contenido de P1 y P1-premium sellada a `clave_cifrado` del dispositivo, válida solo para versiones de bundle `≤ bundle_max` del lease y hasta `exp`. Sin red, el compilador usa esa llave en lugar de la del ticket.
4. **Recibos locales:** sin conexión se registran recibos de uso (hash encadenado, firma con la clave de dispositivo); se suben al reconectar y alimentan LIC-12 (señales de compartición). No cobran ni descuentan.
5. **Banner:** desde **4 días antes** del vencimiento de la suscripción (`premium_hasta`) la app muestra «Conéctate a internet para verificar la fecha de tu suscripción». Se aplica también a `exp` del lease cuando este vence antes [D]. Vencido el lease: modo lectura + edición; nunca se borran datos.
6. **Reloj:** sin red solo hay reloj local; rige LIC-08 (ancla `hora_servidor` + máximo reloj visto; un retroceso de más de 5 min exige renovar en línea).
7. Cancelar no alarga nada: `exp` nunca supera `periodo_fin + 3 d`.

**Tensión: lease largo frente a revocación rápida** (piratería, reembolso, contracargo):

| Riesgo | Qué pasa con un lease largo | Mitigación |
|---|---|---|
| Reembolso, contracargo o baja por piratería | El usuario desconectado conserva el derecho hasta `exp` (≤ 35 días) | La revocación surte efecto en el primer contacto con el servidor (cada arranque con red). Costo marginal ≈ 0 en local (§6.4): la pérdida es, como máximo, un período de suscripción (USD 1.99) [ESTIMACIÓN]. La política vive en [`legal/politica-de-reembolsos-y-bajas.md`](legal/politica-de-reembolsos-y-bajas.md) y su ejecución técnica en §10.9 (reembolso o baja nivel ≥ 2: `premium_hasta = ahora`, `jti` y `did` a `revocaciones`, sin renovar el lease) |
| `rev_epoch` y `min_version` solo llegan con red | Una licencia revocada o un build bloqueado siguen sin conexión | Mismo tope de 35 días; sin conexión no hay bundles nuevos ni actualizaciones, y la rotación mensual de P1 deja obsoleta la llave de lease al expirar |
| Fuga de P1: la llave vive hasta 35 días en el dispositivo (antes, una sesión de ticket) | Ventana más larga para volcar el paquete y redistribuirlo (R-1 ampliado, riesgo R19) | Llave sellada al dispositivo, no exportable; marca de agua por licencia (RE-10 sube de P2 a **MVP para premium**); rotación mensual; revocación; sin P1 para el gratis |
| Cuentas de riesgo (disputa, banderas repetidas, muchos dispositivos) | Un lease largo premia al abusador | **Lease adaptable:** esas cuentas reciben lease corto (7 días [D, propuesta]) o no se renuevan; una disputa (`charge.dispute.created`) corta la renovación |
| Reloj manipulado sin conexión | Alargar el lease | LIC-08: ancla y máximo reloj; un retroceso exige conexión |
| Compartir cuenta con el lease | Varios equipos offline | Máx. 3 dispositivos (S9); recibos locales al reconectar; LIC-12 |

Los tickets prefirmados de 72 h desaparecen del plan (CA-2 cerrada, CA-4 se simplifica). Controles en el doc 19: LIC-07, LIC-17 y LIC-18.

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

**Gratis anónimo: una instalación = un derecho** (sin cuenta no hay quien agrupe dispositivos, DD-1). **Premium: máximo 3 dispositivos** por cuenta (S9; `dispositivos`), con espera de 7 días para cambiar uno (LIC-09). La clave de dispositivo se crea en la app, se guarda en el almacén del SO (Keychain, Credential Manager o archivo cifrado 0600; LIC-02) y no es exportable cuando el SO lo permite. **No se usa huella de hardware** en el MVP. Señales de abuso sin IP persistente (LIC-12): dispositivos por licencia, tasa de tickets, ratio de tickets activados frente a completados, banderas RE-17 y uso simultáneo; una licencia compartida por muchos equipos se marca para revisión.

### 9.11 Integridad, telemetría, revocación y actualizaciones

- **Revocación (LIC-13):** lista firmada de `jti`, `did`, `kid` y builds con `rev_epoch`, descargada con cada renovación de la licencia y cada ticket; `min_version` y `blocked_builds` fuerzan la actualización (RE-18). Revocar detiene la emisión de tickets y la entrega de llaves; no bloquea el acceso del usuario a sus proyectos. Con el lease largo la revocación solo llega al reconectar (§9.7bis).
- **Integridad (RE-13, RE-14):** el cliente verifica el hash del paquete P1 y los de ffmpeg/Chromium, y su firma de código cuando exista; **sin firma oficial (DD-7)** verifica el hash del ejecutable contra el manifiesto firmado con la clave propia (doc 19 RE-40..RE-45). El resultado no se muestra como «manipulado»: se convierte en bandera para Cloud y, si se repite, en degradación no obvia sin tocar datos del usuario. No hay un `if licensed` central: la dependencia real es descifrar P1.
- **Telemetría mínima (RE-17, D15):** máscara de bits (`sig_invalid`, `pack_hash_mismatch`, `debugger_seen`, `dyld_env`, `clock_tamper`, `unsigned_build`), `build_id` y versión, solo dentro de las peticiones de ticket y licencia; sin IP, rutas, procesos ni contenido. Se documenta en la política de privacidad (interés legítimo). Con **DD-10** el servidor **persiste la máscara** (`banderas_integridad`) y `build_id`, con los límites de §10.8 (sin rutas ni nombres de archivo, sin identificadores de hardware, bits fijos enumerados, retención corta); `integridad_ok` se deriva de ella.
- **Actualizaciones (RE-16):** manifiesto firmado con la clave de actualizaciones (`version`, `sha256`, `tamaño`, `fecha_expira`, `min_supported`), con frescura y anti-rollback.
- **Rotación (LIC-14):** firma en línea cada 90 días con solape de 30; paquete P1 con rotación mensual; un `kid` desconocido fuerza renovación.

### 9.12 Build, firma y release

Detalle en [19 §7 y §8](19-antiingenieria-inversa-y-mcp.md). Resumen: perfil `release-dist` y rutas remapeadas (RE-01, RE-02); `--locked`, `cargo deny` y `cargo audit` (RE-30, RE-31); SBOM y atestación de procedencia (RE-33, RE-35); secretos de firma fuera del repo y raíz offline (RE-36); **[DD-7] no hay firma oficial**: Developer ID, hardened runtime y notarización en macOS (RE-07, RE-08) y Authenticode en Windows (RE-19) pasan de «crítico del MVP» a **riesgo aceptado temporalmente, solo mientras la app sea gratis (DD-9: antes del primer cobro se firma)**. Se lanza un DMG sin firmar con instrucciones (en Windows, instalador o portable sin firma). Medidas compensatorias (canal oficial único, SHA-256, firma propia Ed25519 con minisign o equivalente, instrucciones sin desactivar protecciones, criterio para firmar): [19 §7.4](19-antiingenieria-inversa-y-mcp.md), RE-40..RE-45. **Contradicción resuelta por DD-9 (CA-7, «Firma: decisión pendiente»):** el 21 recomienda contratar Apple Developer (USD 99/año, persona física con nombre legal exacto, Developer ID y notarización) **antes del primer cobro**; Windows no puede usar Azure Artifact Signing desde México como persona física (ruta: Microsoft Store/MSIX u OV); y sin firma Sequoia exige «Abrir de todos modos». Q13 y Q14 quedan absorbidas por esa decisión. La app aún no se ha probado en Windows: tarea X6. Aún no se ofuscan flujos ni se usa `PT_DENY_ATTACH` (RE-05, RE-12): disparadores en 19 §10.

### 9.13 Mapa de controles del doc 19 en este plan

| Controles del doc 19 | Decisión / sección aquí | Tarea |
|---|---|---|
| LIC-01, LIC-06, LIC-14 | Claves públicas, respuestas firmadas, rotación (§9.3, §9.11) | C1, C4b |
| LIC-02, LIC-03 | Almacén seguro y `EntitlementGate` único (§4.2, §9.8, §9.10) | C4b, C5 |
| LIC-04, LIC-05 | Ticket de un solo uso y ledger (§7.4, §9.4, §9.6) | C1, C2, CA-3 |
| LIC-07, LIC-08, LIC-17, LIC-18, MCP-22 | Gracia de 72 h (gratis), lease premium, banner y tiempo del servidor (§9.7, §9.7bis) | C5 |
| LIC-16 | Derecho anónimo por instalación (§7.5) | C1, C5, X1 |
| LIC-09, LIC-12 | Dispositivos y señales (§9.10, §10.1) | X1, C2 |
| LIC-10 | Referidos sin fraude (§8.3) | C3 |
| LIC-11 | Derechos por funcionalidad (§7.1 Q-03, §9.5) | C2, C4b |
| LIC-13, RE-18 | Revocación y versiones mínimas (§9.11) | C1, X3 |
| LIC-15 | Escala aviso → suspensión → baja, sin reembolso solo si la conducta está demostrada: política en [`legal/politica-de-reembolsos-y-bajas.md`](legal/politica-de-reembolsos-y-bajas.md), ejecución en §10.9 (Q8 y Q25 cerradas por DD-11, sujeta a abogado) | X4, X2, C1 |
| RE-01..RE-06 | Compilación endurecida (§9.12) | C4a |
| RE-07, RE-08, RE-19 | Firma y notarización: sin firma solo mientras sea gratis; **requisito previo al primer cobro (DD-9)** (§9.12) | C4b |
| RE-40..RE-45 | Medidas compensatorias sin firma oficial (§9.12) | C4b, X3, X6 |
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

### 10.1 Señales antifraude frente a «solo correo y usuario, sin guardar IP» [DD-5: aprobado por el dueño]

05 §10 y 06 PRX-05 prohíben persistir IP; pero limitar tasas, bloquear IPs y frenar el farmeo de referidos exige alguna señal. Esquema de **mínimos**:

| Elemento | Decisión |
|---|---|
| Qué se guarda | `h = HMAC-SHA-256(sal_rotativa, IP truncada)` (IPv4 /32, IPv6 /56). Nunca la IP en claro en BD de negocio. |
| Sal | Clave de servidor que **rota cada 24 h** (se conserva la del día anterior 24 h más para ventanas deslizantes). Para el contador de **referidos** se usa una sal con rotación **semanal** (TTL 7 días) porque el farmeo se reparte en días. |
| Dónde | **Memoria** del proceso y, si hay varias instancias, colección `senales_tmp` con TTL (24 h / 7 d). Cero relación de largo plazo con la cuenta. |
| Qué se asocia | Contadores por `(h, evento)` y, solo en la ventana del bloqueo, pares `(cuenta, h)` para AUT-07. No se perfila ni se enlaza entre días (la rotación lo impide). |
| Qué no se hace | Ni geolocalización, ni huella pasiva del navegador, ni venta o cesión. |
| Logs del proxy | Rotados ≤ 14 días y anonimizados (05 §10, ya vigente). |
| Cambio de política | **Aprobado (DD-5).** La política de privacidad (borrador) cita la IP tratada de forma efímera con hash para seguridad; base: interés legítimo (seguridad y antifraude). Hasheada sigue siendo dato personal a efectos del RGPD [PREVIO]; el abogado lo valida. |
| Banderas de manipulación (RE-17) | Máscara de bits dentro de las peticiones de ticket y licencia, ligada al `jti` opaco; sin IP, rutas ni procesos. El servidor persiste la máscara `banderas_integridad` y `build_id` (DD-10), con retención corta. Mención en la política de privacidad |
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
| Registro de cuenta premium | 5 / día por hash (CAPTCHA siempre desde el 3.º) | | Correos desechables bloqueados (CUO-02) |
| Nueva instalación (`POST /v1/instalaciones`) [DD-1] | **5 / día por hash** [D, calibrable] más prueba de trabajo en cada alta | 1 alta por `install_id` (idempotente) | 429 con `Retry-After` hasta el día UTC siguiente; no bloquea instalaciones ya registradas |
| Lista de registro anticipado [DD-6] | 5 envíos / día por hash | 1 por correo | Doble confirmación; los pendientes caducan a las 48 h |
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
- A2F por correo: Resend primario y respaldo (Brevo/SES) con puerto `Mailer` (10 §4). Con ~20 correos por usuario y mes (README) y el tope de 100/día de Resend gratis, el respaldo se vuelve necesario con ~50 inicios de sesión diarios (con DD-1 solo las cuentas premium usan A2F, y la lista de registro añade 2 correos por persona).

### 10.4 Webhook de Stripe

1. Endpoint propio, solo POST, tamaño máximo pequeño, **cuerpo en bruto** para verificar la firma `Stripe-Signature` con el secreto del endpoint y tolerancia de marca de tiempo (300 s por defecto en las bibliotecas oficiales [PREVIO]).
2. Rechazo si la firma o el tiempo fallan (400, sin detalles).
3. **Idempotencia:** insertar `stripe_event_id` único en `eventos_pago` antes de procesar; reentregas devuelven 200 sin repetir.
4. **No confiar en el orden ni en el contenido del evento:** tras validar, se vuelve a consultar el objeto (suscripción/factura) a la API de Stripe y se recalculan los `derechos` (reconciliación).
5. Eventos mínimos: `checkout.session.completed`, `customer.subscription.created|updated|deleted`, `invoice.paid`, `invoice.payment_failed`, `charge.refunded`, `charge.dispute.created|closed`.
6. Responder 2xx rápido; trabajo pesado asíncrono; reintentos de Stripe tolerados; una tarea periódica reconcilia suscripciones activas contra Stripe cada noche.
7. Claves restringidas (Restricted API Key) con permisos mínimos; secretos en el gestor del VPS (06 SEC).
8. **Segundo proveedor (PayPal, si se activa)**: mismo flujo con verificación de la firma de sus webhooks y consulta del objeto a su API; `eventos_pago` es único por `{proveedor, evento_id}`; los `derechos` se recalculan por unión de fuentes (Q-05) con idempotencia por proveedor; una cuenta no puede tener dos suscripciones activas (se rechaza la segunda) [D, [21](21-pagos-latam-usa-y-fiscal.md) §6.9].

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
| Reembolsada | No desde la fecha del reembolso | Termina Premium **y se revoca la licencia** (§10.9); política en [`legal/politica-de-reembolsos-y-bajas.md`](legal/politica-de-reembolsos-y-bajas.md); pagos y fiscal en [21](21-pagos-latam-usa-y-fiscal.md) |
| Disputada | No de inmediato | Premium suspendido (no es baja por piratería); reevaluar al cerrarse la disputa |
| Suspendida o dada de baja por piratería | No | Niveles 2 y 3 de §10.9; los proyectos del usuario siguen accesibles (RE-20) |
| Días de regalo / pase de día | Sí mientras dure | Por unión (Q-05) |

### 10.7 Qué se monitorea (alertas a canal interno, 06 LOG-04)

Picos de 401/429; ratio de fallos de login y de A2F; fallos de verificación de firma de webhook; eventos Stripe sin procesar > 5 min; desajuste entre Stripe y `suscripciones` (reconciliación nocturna); canjes por hash/día; cuentas con más dispositivos de los permitidos o tickets inusuales; banderas RE-17 repetidas por 1000 licencias; intentos de reutilizar un `tid`; lecturas masivas de recursos MCP; tickets `expirado` tras activar (abuso); desviaciones del ledger; devoluciones/disputas por día y **tasa de disputas mensual** (alerta desde 0.3 %; Visa marca «no conforme» con 5 casos y 0.5 %, [22](22-politica-reembolsos-y-piratería-análisis.md) §4.2 [VERIFICADO docs.stripe.com, 2026-11-20]); tasa de nuevos registros y de conversión; uso de créditos web frente a capacidad; salud del backup (< 26 h); caducidad de certificados; rotación de llaves próxima; cuota de correo (Resend 100/día); altas de instalación por hash y día (picos = farmeo); confirmaciones de la lista de registro.

### 10.8 Datos mínimos que se usarían [DD-8]

Principio: el mínimo para operar, limitar abuso y cobrar. **Nunca** contenido de videos ni guiones, ni huella de hardware. Retenciones marcadas [D] son propuestas por confirmar con el abogado; bases del RGPD [PREVIO], no validadas. Política de reembolsos: [`legal/politica-de-reembolsos-y-bajas.md`](legal/politica-de-reembolsos-y-bajas.md); pagos y fiscal: [21](21-pagos-latam-usa-y-fiscal.md).

| Dato | Para qué | Dónde se guarda | Retención | Base de privacidad |
|---|---|---|---|---|
| `install_id` aleatorio | Sujeto de licencia gratis, cuotas, canjes y aceptación (§7.5) | Almacén seguro del equipo; `instalaciones` en Cloud | Mientras la instalación esté activa; 13 meses sin uso [D] o hasta «Eliminar mi instalación» | Ejecución del contrato (prestar el servicio gratis); identificador no personal por sí solo |
| Clave pública del dispositivo | Firmar peticiones y sellar llaves | `instalaciones` / `dispositivos` | Igual que el sujeto | Ejecución del contrato |
| Aceptación de términos (versión, hash SHA-256, fecha UTC) | Prueba de que se aceptó el texto | `aceptaciones` (append-only, sin IP) | 5 años tras el cierre [J, 05 §10] | Defensa de reclamaciones |
| IP con hash y sal rotativa | Límite de nuevas instalaciones, login, canjes | Memoria o `senales_tmp` | **TTL 24 h** (login, instalaciones) / **7 d** (referidos); la sal rota y no se enlaza entre días | Interés legítimo (seguridad y antifraude); sigue siendo dato personal [PREVIO] |
| Versión de la app (`build_id`) | `min_version`, builds bloqueados, soporte | `instalaciones` / `dispositivos` | Último valor | Interés legítimo |
| **Máscara de bits de integridad** (`banderas_integridad`, RE-17; **[DD-10]**) y `integridad_ok` derivado | Detectar builds manipulados y saber qué control falló. Límites: solo bits fijos con significado enumerado en el [19](19-antiingenieria-inversa-y-mcp.md) (RE-17); sin rutas, nombres de archivo ni identificadores de hardware; sin contenido de proyectos | `instalaciones` / `dispositivos`, ligada al `install_id` o a la cuenta | **Retención corta: 90 días [D]** para la máscara (el derivado, último valor); confirmar con el abogado | Interés legítimo; mencionada en la política de privacidad |
| Contadores de uso y canjes | Cuotas, ledger, referidos | `cuotas_dia`, `ledger_uso`, `canjes`, `recompensas` | 40 d / 400 d / cuenta + 13 meses (§5.4) | Ejecución del contrato |
| Correo y usuario (solo premium) | Cuenta, A2F, avisos | `usuarios` | Vida de la cuenta | Contrato |
| ID de cliente de Stripe (solo premium) | Suscripción, facturación, cupones | `suscripciones` | Mientras exista la cuenta | Contrato; **la tarjeta la guarda Stripe**, no Ferimenty |
| Correo + consentimiento (lista de registro) | Avisar la apertura de la web | `lista_registro` | Hasta 30 días tras la apertura o la baja [D]; pendientes 48 h | Consentimiento (doble confirmación) |
| *Pendiente de confirmar:* `huella_tarjeta_hmac` (§10.1) | Detectar autoreferidos con tarjeta | `suscripciones` | Cuenta | No figura en la lista del dueño: decidir si se conserva (Q24) |

Fuera de la lista y por tanto **no se guardan**: contenido de videos y guiones, huella de hardware, IP en claro, ubicación, rutas y nombres de archivo, y cualquier dato fuera de los bits enumerados de RE-17 (DD-10). Aplicados en los borradores legales y en 05 §3.21 (2026-11-20), pendientes del abogado; sigue pendiente el ajuste de 05 §10 y 06 PRX-05 (§4.3).

### 10.9 Reembolsos, avisos de renovación, bajas y aceptación al suscribirse [DD-8, doc 22]

Fuente de las reglas: [`legal/politica-de-reembolsos-y-bajas.md`](legal/politica-de-reembolsos-y-bajas.md) (borrador, [J]) y [22](22-politica-reembolsos-y-piratería-análisis.md) (análisis, con lo verificado y lo no verificado por país). El dueño las **aprobó como propuesta (DD-11, 2026-11-20)**; falta la revisión del abogado.

| Regla | Valor propuesto |
|---|---|
| Garantía | **Primer cobro, 7 días naturales, sin preguntas y 0 % de penalización**; un reembolso por cuenta, por método de pago (`huella_tarjeta_hmac`) y por `install_id`. Mínimos locales: México el mayor entre 7 naturales y 5 hábiles; Argentina 10; Brasil 7; UE y Reino Unido 14 (parte no verificada, [22](22-politica-reembolsos-y-piratería-análisis.md) §2) |
| Después de la ventana | Sin reembolso por «no me gustó»: se cancela y no se cobra más |
| Anual, días 8-30 | Discrecional, una sola vez: `reembolso = P × (365 − d) / 365 − 0.07 × P` (comisión real ≈ 7 %, rango 6-9 %); ejemplo con P = 14.99 y d = 15: 14.37 − 1.05 = **13.32** [ESTIMACIÓN; 7 % por confirmar] |
| Por ley o por falla | Cobro no autorizado o duplicado, renovación sin aviso, falla grave atribuible (más de 48 h seguidas o 3 veces), no entrega, cuenta de menor: reembolso o crédito proporcional |
| Aviso de renovación | Mensual **7 días** antes; anual **30 días** antes (mínimo legal en México: 5 días naturales); con monto y fecha |
| Cancelación | Un clic; acceso hasta el final del período; sin pantallas de retención obligatorias |

**1. Solicitud de reembolso.** `POST /v1/suscripciones/reembolso` (cuenta autenticada). Cloud comprueba que es el primer cobro (`suscripciones.primer_cobro_en`), el país de facturación que informa el proveedor de pago (nunca la IP) y la ventana aplicable; anota la fila en `reembolsos` y pide a Stripe el reembolso total. El webhook `charge.refunded` (§10.4) fija el estado «reembolsada». Los reembolsos discrecionales y legales los aprueba una persona y quedan en `auditoria_admin` (06 ADM-09). Stripe **no devuelve** sus comisiones del cobro original (§6.1): cada reembolso cuesta la comisión (≈ USD 0.29-0.35 en mensual, 0.94-1.38 en anual).

**2. Efecto en derechos y licencia** (la tensión de §9.7bis). Ante un reembolso, un contracargo o una baja de nivel 2 o superior: (a) `premium_hasta = ahora` y se cancela la suscripción en el proveedor; (b) los `jti` y `did` de la cuenta entran en `revocaciones` con `rev_epoch + 1`; (c) no se renueva el lease ni se entrega la llave de bundles nuevos; (d) las recompensas de referidos del canje relacionado se congelan. Con el lease de hasta 35 días la revocación llega cuando el equipo se conecta; la política dice que la decisión rige desde la fecha comunicada aunque el equipo tarde en enterarse. Las cuentas con una baja de nivel 1 o con banderas reciben lease de 7 días (§9.7bis).

**3. Avisos de renovación.** Un trabajo nocturno envía el aviso por Resend, **no** con el recordatorio nativo de Stripe, que para mensual sale a 2-3 días y no alcanza los 5 días naturales de México [VERIFICADO docs.stripe.com, 2026-11-20, vía [22](22-politica-reembolsos-y-piratería-análisis.md) §4.2]. Mensual a −7 días, anual a −30; sin enlaces de inicio de sesión (Términos 14.6); se registra como acción `aviso_renovacion_enviado` con el identificador del mensaje, no la dirección. Costo: un correo por pagante mensual y mes (≈ 100 al mes con 100 pagantes, dentro de los 3000 mensuales de Resend gratis, §6.3). Una subida de precio exige 30 días de aviso y aplica desde la siguiente renovación.

**4. Aceptación al suscribirse.** Antes de crear la sesión de Checkout, Cloud exige **casillas separadas, ninguna premarcada**, cada una con su versión y huella (05 §3.20-3.21):

| # | `documento_codigo` | Modo |
|---|---|---|
| 1-3 | `terminos`, `contrato_licencia`, `uso_aceptable` | aceptación |
| 4 | `reembolsos_bajas` (nuevo) | aceptación |
| 5 | `privacidad` | informativo (lectura) |
| 6 | `renovacion_automatica` (nuevo) | aceptación, **justo sobre el botón de pago, con precio, moneda, periodicidad, fecha del primer cobro y descriptor visibles** |
| 7 | `ejecucion_inmediata` (nuevo) | aceptación, solo donde la ley permita la renuncia al desistimiento |

Se inserta **una fila por documento** con `accion = pago`, `canal` (`web`/`app_local`), fecha **UTC del servidor**, versión y SHA-256 del texto exacto mostrado, **sin IP**. Como el texto de la casilla 6 lleva importes, el `ctx` de esa fila guarda `{plan, monto_minor, moneda, periodicidad, fecha_primer_cobro, descriptor, sha256_texto_mostrado}`. Sin las filas no se crea el Checkout: el cobro recurrente solo empieza tras la casilla 6. La aceptación del primer arranque (por `install_id`) no sustituye a la del pago. Conservación: vida de la cuenta y 5 años [J] (cubre el mínimo de California de 3 años, o 1 año tras terminar [secundaria]). Textos de las casillas, de la pantalla de pago y de los correos (español e inglés): [22](22-politica-reembolsos-y-piratería-análisis.md) §8.3-§8.4.

**5. Baja por piratería** (colección `bajas`). Conductas: las de la política §10.1 (parchear o descompilar, compartir o revender licencias, forjar tickets, referidos falsos, extraer activos protegidos, evadir cuotas con MCP o automatización, fraude de pago).
- **Prueba:** ninguna baja sale de una sola señal. Hacen falta **dos señales independientes** de clases distintas (`uso`: dispositivos por licencia, tasa de tickets, ratio activados/completados, recibos locales, LIC-12; `integridad`: `integridad_ok = false` o build no oficial, que **por sí sola nunca basta**; `referidos`: canjes que incumplen §8.3; `pago`: huella repetida o disputas abusivas) **o evidencia directa** (ticket o licencia forjados, activos redistribuidos con marca de agua RE-10), más **revisión humana** antes del nivel 3. No hay baja definitiva solo automática.
- **Escala:** 0 observación (sin efecto visible) → 1 aviso (7 días para corregir; correo y banner; el gratis anónimo solo en la app con un `codigo_aviso`) → 2 suspensión (hasta 14 días: sin tickets ni renovación del lease; el usuario sigue pudiendo abrir, exportar y descargar sus proyectos, RE-20) → 3 baja (revocación y cierre de la cuenta premium; sin aviso previo solo en conducta flagrante).
- **Dinero:** sin reembolso **solo si la conducta está demostrada**; si no, reembolso proporcional del período no usado.
- **Apelación:** 30 días desde la comunicación; la resuelve otra persona en 10 días hábiles; si prospera, se restablece, se acreditan días o se reembolsa proporcional y se borra la bandera.
- **Dato antifraude:** `lista_antifraude` guarda el HMAC del correo, del `install_id` y de la huella de pago, el motivo por código y la fecha, 24 meses [J], sin IP. Limitación honesta: tras una reinstalación el `install_id` es nuevo y no coincide con el HMAC bloqueado (DD-1); para el gratis lo efectivo es el tope por hash de IP (Q-10) y, para el premium, el correo y la huella de pago.
- **Fuera de la escala:** una disputa no es una acusación de piratería (suspende Premium, §10.6); los menores y las denuncias de voz siguen sus propios procedimientos (doc 13).

---

## 11. Flujo principal: alta → canje → ticket → generación

El diagrama es el flujo de una **cuenta premium**. El gratis anónimo sigue §7.5 (alta de instalación sin cuenta, sin correo ni A2F); desde el paso del ticket el flujo es el mismo con `install_id` como sujeto.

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

Esfuerzo (puntos: S=1, M=2-3, L=4, XL=6; las cifras nuevas son [ESTIMACIÓN]). **Antes de las decisiones del 2026-11-19:** Claude 20 (C1=4, C2=3, C3=3, C4=6 [C4a=2, C4b=4], C5=4), Codex 19 (X1=6, X2=4, X3=3, X4=5, X5=1), ≈ 51/49. **Tras DD-1..DD-8:** C1 +1 (instalaciones, lease, día UTC), C3 +1 (canje por `install_id`, topes mensuales), C5 +1 (lease, banner, `install_id`, recibos), X1 +2 (alta de instalaciones, tope por hash, endpoints de la lista de registro), X4 +1 (privacidad, términos de instalación anónima) y **X6 nueva (+5, Codex)**; **W1 nueva (+2, Claude)**. Con esos cambios y sin `CA-3`: **Claude 25** (C1=5, C2=3, C3=4, C4a=2, C4b=4, C5=5, W1=2) y **Codex 27** (X1=8, X2=4, X3=3, X4=6, X5=1, X6=5), ≈ 48/52. El hueco de los endpoints de licencias (`[CA-3]`): con la opción A (+2 en X1) quedaría 25/29 (≈ 46/54); con la opción B (**C6**, +2 en Claude) queda **27/27 = 50/50**. Por eso la recomendación de CA-3 pasa a **B**. Los puntos de X6 y W1 son los más inciertos (nunca se ha probado la app en Windows). Si el dueño elige A, conviene mover C5 parcial a Codex o repartir X6 entre ambos.

### 12.2 Tabla

| Tarea | Dueño | Entregables | Posee (archivos/áreas) | Criterio de salida verificable | Depende de | ¿Puede empezar ya? |
|---|---|---|---|---|---|---|
| **C1** Contrato de derechos y tickets + modelo de datos Mongo | Claude (orquesta agentes) | Especificación de `FRL1` (con lease premium, §9.7bis), `FTK1`, alta de instalación anónima (§7.5), día UTC, API app↔Cloud (OpenAPI), claves y rotación; colecciones, índices, TTL y `$jsonSchema` de §5.4 (incluidas `reembolsos`, `bajas` y `lista_antifraude`) y el esquema de aceptaciones de 05 §3.21; semillas de pruebas; **[DD-10]** `banderas_integridad` (máscara de bits, retención corta) y `integridad_ok` derivado en `instalaciones` y `dispositivos` | `docs/contratos/CLOUD-*.md`, `crates/ferimenty-cloud-contract/` (propuesto) | Esquemas validan con ejemplos buenos y malos; pruebas de firma/verificación Ed25519 con vectores; revisión cruzada de Codex (X5) sin hallazgos críticos | Ninguna | **Sí (primero)** |
| **C2** Motor de cuotas (dominio puro) | Claude | Crate `ferimenty-entitlements`: reglas Q-01..Q-09, día por zona con reloj inyectado, esfuerzo, créditos | `crates/ferimenty-entitlements/` | Pruebas de propiedades (p. ej. con `proptest`): nunca > 4 gratis/día; día y DST correctos; unión de fuentes; idempotencia; `high` imposible en gratis; cobertura de los ejemplos R1-R13 | Tipos de C1 (puede usar tipos propios al inicio) | **Sí** |
| **C3** Motor de referidos (dominio puro) | Claude | Crate `ferimenty-referrals`: tipos P/F, canje por `install_id` o cuenta, elegibilidad, ciclos, cupón 30/40, pases, topes mensuales y anuales, antifraude (§8.7) | `crates/ferimenty-referrals/` | Pruebas de propiedades: un canje por tipo en la vida; topes anuales; nunca 30+40 apilados; cupón anual como saldo; R1-R13 | Tipos de C1 | **Sí** |
| **C4a** Anti-ingeniería inversa del cliente y MCP, sin servidor (F0 del doc 19) | Claude | Perfil `release-dist` y rutas remapeadas (RE-01, RE-02); `cargo deny` y `cargo audit` (RE-30, RE-31); confirmación fuera de banda, catálogo fijo y anotaciones del MCP (MCP-09, MCP-01, MCP-10, MCP-21); ámbitos, también en stdio (MCP-05, MCP-25); topes y texto fijo (MCP-07, MCP-08, MCP-12, MCP-18); clasificación P0/P1 (MCP-15) | `crates/ferimenty-adapter-mcp/`, `Cargo.toml` (perfiles), `deploy/`, `scripts/` de build | `delete_project` no borra sin aprobación; `--scope read` rechaza `assemble_video`; `strings` sin rutas del usuario; `tools/list` igual al catálogo | Ninguna (las skills ya se aplicaron, 19 §13) | **Sí**
| **C4b** Anti-ingeniería inversa: gate, paquete cifrado y release (F1 del doc 19) | Claude | `EntitlementGate` en `ferimenty-app` (LIC-03); paquete P1 cifrado y llaves por ticket (RE-09, LIC-11); verificación de licencia y respuestas firmadas (LIC-01, LIC-06); integridad y banderas (RE-13; RE-17 con la máscara de bits y sus límites, DD-10); empaquetado sin firma oficial con SHA-256 y firma propia minisign (RE-40..RE-45, DD-7) mientras la app sea gratis; **[DD-9]** firma y notarización de macOS y Store/OV en Windows (RE-07, RE-08, RE-19) como requisito previo al primer cobro; canal de actualización (RE-16); SBOM y atestación (RE-33, RE-35); pruebas ofensivas P-01..P-22 | `crates/ferimenty-app/` (gate), `crates/ferimenty-playbook/`, `deploy/`, `scripts/` | Informe de pruebas ofensivas y criterio de salida F1 del doc 19 §10; parchear el contador local no produce videos; ticket repetido falla | C1 (formatos y llaves) | No: tras C1
| **C5** Integración en el cliente local | Claude | Cliente de tickets y licencias (almacén seguro LIC-02, `install_id` y alta anónima, renovación, `hora_servidor`, gracia de 72 h en gratis, lease premium con llave de lease, recibos locales y banner de 4 días), mensajes de límite en front y MCP, integración con el `EntitlementGate` de C4b | `crates/ferimenty-adapter-http`, `-mcp` (solo la parte de tickets), `-app`, `front/` (puntos de integración) | E2E: sin cuota el MCP devuelve error legible; gratis sin conexión 73 h no genera y sí edita; premium con lease vigente genera sin red y a 4 días del vencimiento muestra el banner; sin red no se falla abierto | C1, C2, C4b (gate) y los endpoints de X1 (login) | No: tras C1 y X1-login
| **X1** Servicio Ferimenty Cloud de autenticación | Codex | Registro premium, login, A2F, sesiones, límites, bloqueo de IP, CAPTCHA, hash de IP (§10); registro de dispositivos premium (`dispositivos`, máx. 3); **alta de instalaciones anónimas** con tope de 5 por hash de IP y día y prueba de trabajo (§7.5); endpoints de la lista de registro anticipado (§6.8). Los endpoints de licencias, tickets y llaves, según `[CA-3]` | `crates/ferimenty-cloud/` (propuesto) y su `deploy/` | Pasan los tests de 06 (AUT-01..12, ADM-02/03/07): respuesta uniforme, 429, bloqueo progresivo, A2F, anti-enumeración; la 6.ª alta de instalación del día desde un mismo hash de IP es rechazada; un 4.º dispositivo premium es rechazado; la doble confirmación de la lista de registro respeta el cupo de 50 | Docs 05/06; C1 para dispositivos y endpoints de licencia | **Sí** (auth); endpoints de licencia tras C1
| **X2** Integración Stripe | Codex | Checkout (solo tras registrar las aceptaciones de §10.9), Customer Portal, webhooks firmados e idempotentes, cupones 30/40, ciclo de vida, impuestos; reembolsos y avisos de renovación de §10.9; segundo proveedor (PayPal) como interfaz, sin activarlo hasta aprobar los micropagos | `crates/ferimenty-cloud/` módulo pagos | Pruebas con Stripe CLI/modo prueba: firma inválida rechazada, reentrega idempotente, estados §10.6, cupón en la siguiente factura, reconciliación nocturna | **C1** (tablas `suscripciones`, `derechos`, `eventos_pago`) y Q1 | No: tras C1 |
| **X3** Despliegue y operaciones | Codex | Cloud VPS, Mongo, TLS, secretos, backups, observabilidad, alertas de fraude (§10.7) y de banderas RE-17; hospedaje del manifiesto de actualización firmado, de la lista de revocación (RE-16, LIC-13) y de los SHA-256 y firmas minisign de los artefactos (RE-40..RE-45); procedimiento de custodia de la raíz (Q12) | `deploy/cloud/`, scripts de operación | Restauración de prueba, alertas disparadas, renovación TLS, restic cifrado verificado; la raíz no está en el servidor | Decisión de infraestructura (D2) | Parcial: ya (VPS/Mongo/backups); alertas tras X1/X2
| **X4** Legal/comercial + front de precios, facturación y referidos | Codex | Términos de suscripción, reembolsos y baja por piratería (LIC-15; borrador en [`legal/politica-de-reembolsos-y-bajas.md`](legal/politica-de-reembolsos-y-bajas.md), análisis en [22](22-politica-reembolsos-y-piratería-análisis.md), pagos y fiscal en [21](21-pagos-latam-usa-y-fiscal.md)), términos de referidos, términos y aceptación para la instalación anónima, privacidad (Stripe, IP con hash y sal rotativa por DD-5, `install_id`, lista de registro, máscara de integridad con sus límites, DD-10); reembolsos y bajas aprobados como propuesta (DD-11), pendientes del abogado, textos de precios; pantallas de precios, facturación, referidos y **las siete casillas de aceptación de §10.9** | `docs/legal/`, `front/` (pantallas) | Borradores sin `[POR COMPLETAR]` salvo datos del dueño; pantallas con las capturas de 07 y contrato probado | Legal: ninguna. UI: contratos C1/C2/C3 | Legal **sí**; UI tras C1-C3
| **X5** Revisión crítica de este plan y del doc 19 | Codex | Informe de hallazgos por severidad | `docs/20-revision-codex-plan-suscripcion.md` (nuevo) | Cada hallazgo mapeado a decisión/supuesto aceptado o cambiado; las `CA-n` comentadas | Documentos 18 y 19 | **Sí**
| **X6** Portabilidad Windows/Linux de la app local (DD-7) | Codex | (1) Inventario de dependencias de macOS (rutas, Keychain, `say`, Brave, ffmpeg-full); (2) **TTS alternativo**, porque la voz con `say` es solo de macOS: Windows con SAPI5 [PREVIO] (llamada nativa o sidecar) y Linux con un sidecar HTTP (motor a decidir según [12](12-voces-incluidas.md); candidatos Kokoro, Piper, eSpeak NG [PREVIO], licencias por verificar); (3) rutas de datos por plataforma y nombres reservados de Windows (MCP-13); (4) captura con Chromium/Chrome/Edge/Brave por CDP: detección del ejecutable y flags; (5) ffmpeg con libass: empaquetado o detección y hash (RE-38); (6) almacén seguro: Credential Manager / Secret Service (LIC-02); (7) instalador o portable **sin firma** en Windows y paquete tar/AppImage en Linux, con SHA-256 y firma minisign (RE-40..RE-45) y guía de instalación; (8) CI con matriz Windows y Linux | `crates/ferimenty-adapter-*` (partes por plataforma), `deploy/windows/`, `deploy/linux/`, scripts de CI (propuestos) | **Salida:** (a) `cargo test --workspace` en verde en Windows y Linux; (b) video de prueba de 8 escenas (perfil fake) ensamblado en ambos con ffmpeg real, con duración correcta; (c) una narración con el TTS alternativo en cada SO, audio no vacío y alineación calculable (la calidad auditiva se evalúa aparte, doc 12); (d) captura PNG por CDP sin fallo; (e) MCP por stdio probado con un cliente en cada SO; (f) instalación y desinstalación en una máquina Windows limpia hecha por el dueño (nunca se ha probado la app allí), siguiendo las instrucciones publicadas; (g) el almacén seguro guarda y recupera `install_id` y claves; (h) lista de limitaciones conocidas | C5 (almacén y licencias) para la integración; nada para empezar | **Sí** (inventario, rutas, CI); la prueba en Windows depende del dueño |
| **C6** Endpoints de licencias, tickets, llaves y revocación en Cloud (**solo si se elige `CA-3` = B**) | Claude | Implementación de esos endpoints sobre los crates de dominio | `crates/ferimenty-cloud/` (módulo licencias, acordado con X1) | Pruebas de contrato de C1; ticket repetido rechazado; lease y revocación probados | C1, X1 (esqueleto) | No: tras C1 y la decisión CA-3 |
| **W1** Página de información y lista de registro anticipado (front, DD-6) | Claude | Página o pestaña de información de Ferimenty y formulario (solo correo + consentimiento), doble confirmación (correo 1 de confirmación; correo 2 de bienvenida), cupo de 50, contador de «cupo lleno», baja | `front/` (página de información; propuesto `front/info/`) | Flujo completo en modo prueba con Resend; cupo 50 respetado; sin otros datos ni IP en claro; texto de consentimiento con versión y hash | Endpoints de X1 y dominio verificado en Resend | **Sí** (maqueta); integración tras X1 |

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
  X6["X6 portabilidad Windows y Linux"]
  W1["W1 pagina y lista de registro"]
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
  X1 --> W1
  X6 -.-> C5
```

Orden recomendado: **ola 1** (ya): C1, C2, C3, C4a, X1, X4-legal, X3-infra, X5, X6 (inventario y CI) y la maqueta de W1. **Ola 2**: X2, C4b, X4-pantallas. **Ola 3**: C5 e integración E2E. Hito común de integración: login (X1) → licencia (C1) → ticket (C2) → pago (X2) → canje (C3) verificados de punta a punta.

---

## 13. Riesgos

| # | Riesgo | Impacto | Mitigación |
|---|---|---|---|
| 1 | Fraude de referidos (cuentas falsas, autoreferidos) | Cupones y días regalados | Elegibilidad (§8.3), topes anuales, huella de tarjeta, señales de IP, revisión manual |
| 2 | Reinstalación y múltiples instalaciones sin cuenta (DD-1) | Evadir 4/día reinstalando | **Aceptado por el dueño.** Tope de 5 altas por hash de IP y día (≤ 20 videos/día por hash), prueba de trabajo, atestación de versión e integridad, topes de referidos; costo marginal ≈ 0 en local |
| 3 | Devoluciones y disputas | A USD 1.99 una disputa de USD 15 equivale a 7.5 meses de ingreso | Reembolso fácil y pronto (X4), descriptor claro del cobro, Radar si crece, cancelación en un clic |
| 4 | Piratería del binario | Pérdida de ingreso | §9 y doc 19: valor en el servidor, paquete P1 cifrado con rotación mensual, marca de agua, revocación; precio bajo reduce el incentivo. Riesgo residual aceptado: un pagante extrae la llave y redistribuye (19 R-1) |
| 5 | Abuso del MCP (bucles, inyección) | Quema de cuota o cómputo; borrado de proyectos (hoy `delete_project` no pide confirmación) | §9.8: clases y ámbitos, confirmación fuera de banda, topes, idempotencia, texto fijo; C4a lo corrige antes del cobro |
| 6 | Costo del tope web | Pérdida por usuarios intensivos en Fase B | 40 créditos; 3 créditos/día en regalos; Fase B condicionada; mecanismo dinámico |
| 7 | Cambios fiscales | IVA/ventas digitales; registro en UE/EE. UU. | Stripe Tax sin código; restringir países; plan B MoR en anual; Q1 |
| 8 | Dependencia de Stripe y cuentas congeladas | Pérdida de cobro | Reconciliación, exportes mensuales, plan B Paddle/Polar |
| 9 | Cambio de comisiones | Margen | Revisar trimestralmente; marcas [VERIFICADO] con fecha |
| 10 | Caída de Cloud | Nadie genera | Gracia de 72 h en gratis (solo edición) y lease de hasta 35 días en premium (generan sin red); Cloud pequeño y simple; alertas; backups |
| 11 | Privacidad: hash de IP | Reclamo regulatorio | Aprobado (DD-5), TTL corto, política de privacidad actualizada en el borrador (falta el abogado), sin perfilado |
| 12 | Menores | Pagos y edad | MVP 18+ (09), edad contractual, 13 §3 |
| 13 | Resend 100 correos/día | A2F no llega | Respaldo (Brevo/SES) o Pro |
| 14 | Pérdida de la llave raíz | Pérdida de control de firmas | Copia offline cifrada en dos lugares |
| 15 | Fuga de la llave de servicio | Licencias falsas | Rotación 90 días; revocación firmada por la raíz |
| 16 | Parche local de la comprobación | Video sin pagar | Sin ticket no hay llave de P1 (RE-09); sin `if licensed` central (RE-14); banderas y degradación (§9.11) |
| 17 | Contradicciones CA-1, CA-3, CA-4 y CA-6 sin cerrar (CA-2, CA-5 y CA-7 cerradas por DD-2, DD-10 y DD-9) | Retrabajo en C1 y C5 | El dueño decide antes de que C1 congele `FTK1` y la API |
| 18 | Distribución sin firma oficial (DD-7) | Advertencias de Gatekeeper y SmartScreen que frenan la instalación; builds manipulados distribuidos por terceros; menos garantía de integridad | **Aceptado por el dueño solo mientras la app sea gratis; antes del primer cobro se firma (DD-9).** Canal oficial único, SHA-256, firma minisign propia, instrucciones sin desactivar protecciones, criterio para firmar (doc 19 §7.4) |
| 19 | Lease premium largo frente a revocación rápida (DD-2) | Hasta 35 días de uso tras un reembolso o baja si el usuario no se conecta; llave P1 más tiempo en el equipo | §9.7bis: revocación al reconectar, lease adaptable de 7 días para cuentas de riesgo, marca de agua en MVP, rotación mensual; pérdida acotada a ≈ un período |
| 20 | La web no se usa en Windows ni se ha probado la app allí (DD-7) | Fallos de portabilidad al abrir a más usuarios | X6; el dueño prueba en Windows antes de anunciar soporte |
| 21 | Rechazo o restricción de la cuenta de Stripe México ([21](21-pagos-latam-usa-y-fiscal.md) §3) | Sin cobro | RFC y nombre exactos, descripción clara, soporte de Stripe; plan B: PayPal micropagos, Polar o tiendas |
| 22 | Retención de fondos y disputas más severas en PayPal | Flujo de caja | Stripe como principal; PayPal solo como segundo método y con la misma política de reembolsos |
| 23 | IVA o nexo económico en el país del comprador (EE. UU. por estado; LATAM) | Obligaciones de registro no cumplidas | Vender solo en México y EE. UU. al inicio y los países que autorice el contador (Q11); Managed Payments como plan B fiscal; contador (Q1) |
| 24 | SmartScreen sin reputación y advertencias de Gatekeeper | Instalaciones perdidas y soporte | DD-9 (firma de macOS antes del primer cobro, Store/OV en Windows); RE-40..RE-45 |
| 25 | Disputas por negar reembolsos: una disputa cuesta 4-9 veces el cobro (§10.9, [22](22-politica-reembolsos-y-piratería-análisis.md) §5) y una tasa ≥ 0.5 % con 5 casos marca la cuenta | Restricción de la pasarela | Garantía de 7 días sin preguntas, descriptor claro, avisos, cancelación en un clic; alerta de tasa de disputas (§10.7) |
| 26 | Baja por piratería sin debido proceso (falso positivo, decisión automática, retener dinero) | Daño al usuario honesto, reclamo de consumo o de datos | Dos señales independientes y revisión humana, apelación de 30 días, sin reembolso solo si está demostrado, RE-17 nunca basta (§10.9) |

---

## 14. Checklist de verificación

- [ ] El gratis no puede obtener un 5.º ticket del día UTC por una misma instalación por ninguna vía (local, MCP, web), probado con reloj del dispositivo alterado; la cuota se reinicia a las 00:00 UTC.
- [ ] La 6.ª alta de instalación del día desde un mismo hash de IP recibe 429; reenviar el alta de un `install_id` es idempotente (§7.5).
- [ ] Premium con lease vigente genera sin red; el banner aparece 4 días antes del vencimiento; con el lease vencido solo lectura y edición; el lease nunca supera 35 días ni `periodo_fin + 3 d` (§9.7bis).
- [ ] `high` rechazado en gratis en servidor aunque se edite la licencia local.
- [ ] Un ticket usado dos veces falla; un ticket de otro dispositivo falla.
- [ ] Sin conexión > 72 h no se genera; con conexión se renueva en silencio.
- [ ] Webhook: firma inválida rechazada; reentrega idempotente; reconciliación nocturna sin diferencias.
- [ ] Todas las respuestas de login/registro/canje son uniformes (cuerpo, código, tiempo).
- [ ] Límites 429 verificados; backoff y CAPTCHA activados; bloqueo de IP temporal con tope de 24 h.
- [ ] Sin IP en claro en BD (`grep` sobre colecciones); `senales_tmp` con TTL; los datos persistidos coinciden con §10.8 (sin máscara RE-17, sin huella de hardware).
- [ ] Canje: segundo P rechazado; segundo F rechazado; interruptor estricto probado.
- [ ] Cupón 30 → 40 solo por suscripción real sin devolución y con otra tarjeta; nunca apilado.
- [ ] Contadores recalculados desde el ledger coinciden con `cuotas_dia`.
- [ ] Restauración de backup probada con el replay de lápidas (05 §11).
- [ ] La política de privacidad y los términos publicados antes de cobrar.
- [ ] Checkout sin las casillas de §10.9 (o con alguna premarcada) no se crea; cada aceptación guarda versión, SHA-256, fecha UTC y `ctx` de precio, sin IP.
- [ ] Reembolso de garantía dentro de la ventana: Premium termina, `jti` y `did` entran en `revocaciones`, y el equipo conectado pierde el lease en la siguiente renovación; el segundo reembolso de garantía con la misma huella de tarjeta o `install_id` se rechaza.
- [ ] Aviso de renovación enviado 7 días (mensual) o 30 (anual) antes, sin enlaces de inicio de sesión y con acción `aviso_renovacion_enviado`.
- [ ] Una baja de nivel 3 sin al menos dos señales independientes (o evidencia directa) y revisión humana es rechazada por el dominio; `integridad_ok = false` solo nunca da de baja; el usuario conserva acceso a sus proyectos.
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
- [ ] (DD-7, sustituye a la firma/notarización) El artefacto publicado coincide con su SHA-256 y verifica con la clave pública minisign siguiendo las instrucciones publicadas, probado por un tercero (RE-40..RE-45); las instrucciones no piden desactivar protecciones de forma permanente.
- [ ] Pruebas ofensivas P-01..P-12, P-14..P-18, P-21 y P-22 del doc 19 ejecutadas sobre la versión candidata, con informe firmado.
- [ ] Revisión X5 (docs 18 y 19) sin hallazgos críticos abiertos y las `CA-n` abiertas (CA-1, CA-3, CA-4, CA-6) decididas.

---

## 15. Supuestos numerados (confirmar o corregir)

| # | Supuesto |
|---|---|
| S1 | La cuenta de Stripe será de **México** (persona física con actividad empresarial) si el dueño lo confirma (Q1); las cifras de EE. UU. e Irlanda son comparación. |
| S2 | El precio global se cobra en **USD**; si la cuenta liquida en MXN, aplica +2 % de conversión. Las tarjetas mexicanas se cobran en MXN (35 / 269) sin conversión. |
| S3 | El día de cuota es **UTC**, con el reloj del servidor (D6, DD-3). |
| S4 | El tipo de código (P/F) depende de si el dueño tiene una **suscripción pagada** vigente al canjear (no los pases ni los días regalados) [DD-4]. |
| S5 | «Un solo código del mismo tipo» = un P y un F por vida; existe un interruptor para «uno en total». |
| S6 | Los 2 videos extra son para el **invitado** (no para el dueño). |
| S7 | El dueño no premium recibe un pase de 1 día calendario, elegible dentro de 90 días, máx. 2 en inventario y 12 al año. |
| S8 | Se canjea hasta 14 días tras crear la cuenta del invitado. |
| S9 | Gratis anónimo: una instalación = un derecho (sin cuenta no se agrupan dispositivos); premium: máx. 3 dispositivos; cambio de dispositivo con espera de 7 días. |
| S10 | Regeneración gratis: 6 por video y 20 por día; premium: tope técnico de 100 por video. |
| S11 | En la web (Fase B), el gratis tiene 1 video/día con prioridad baja (cuenta dentro de los 4). |
| S12 | Pesos de crédito: `low` 1, `medium` 1.5, `high` 2 (a recalibrar con mediciones del VPS, doc 08). |
| S13 | Los días de regalo dan hasta 3 créditos/día de nube. |
| S14 | Garantía de 7 días del primer cobro, 0 % de penalización; después sin reembolso por insatisfacción; anual días 8-30 discrecional con prorrateo menos ≈ 7 %: [`legal/politica-de-reembolsos-y-bajas.md`](legal/politica-de-reembolsos-y-bajas.md) y [22](22-politica-reembolsos-y-piratería-análisis.md), **aprobada por el dueño como propuesta (DD-11)**; pendiente de revisión por el abogado. |
| S15 | Gracia de 3 días en `past_due`. |
| S16 | Paquetes de créditos o prepagos: fuera del MVP. |
| S17 | **[DD-6]** El VPS de IA (Fase W) se renta con ≥ 40 de 50 cupos confirmados en la lista de registro **y** ≥ 25 pagantes sostenidos dos meses (§6.8); sustituye a «≥ 400 en lista de espera». |
| S18 | Máx. 2 canjes elegibles por dueño desde el mismo hash de IP en 7 días. |
| S19 | El MVP es 18+ (09 §5), por lo que no se cobra a menores. |
| S20 | La mezcla de pagantes es 70 % mensual / 30 % anual. |
| S21 | Máx. 4 cupones de referido por cuenta al año. |
| S22 | El tipo de cambio es 18 MXN/USD y 1.15 USD/EUR (ambos [ESTIMACIÓN]); el cálculo de neto de §6.1b y §6.5 usa 18. |
| S23 | El Cloud VPS pequeño cuesta ~EUR 5 al mes (sin verificar). |
| S24 | El cálculo base de §6.5 usa la fila de tarjeta internacional de EE. UU. (peor caso, +1.5 %) para mensual y anual; la proporción real de tarjetas internacionales no está medida [ESTIMACIÓN]. |
| S25 | Las conversiones de gratis a premium (3-10 %) son hipótesis sin medir. |
| S26 | **[DD-1]** Local y MCP exigen una instalación registrada (`install_id`) para generar; la cuenta solo es obligatoria para premium. |
| S27 | Turnstile se acepta como tercero; si no, ALTCHA. |
| S28 | Precios sin impuestos incluidos; Stripe Tax añade el impuesto donde el dueño esté registrado. La obligación de mostrar precios con impuestos a consumidores de la UE queda a revisar por X4. Europa no se activa hasta resolver el IVA UE o contar con un MoR ([21](21-pagos-latam-usa-y-fiscal.md) §3). |
| S29 | La `FRL1` gratis dura 48 h con gracia de 72 h desde el último `iat`; la premium es un lease de hasta 35 días con gracia de 3 días (DD-2; ajustar con datos de uso). |
| S30 | **[DD-7]** No hay firma oficial al lanzar; la cuenta Apple Developer (99 USD al año) y el certificado de Windows se contratan al cumplirse el criterio de doc 19 §7.4. |
| S31 | Los activos P0 (los que el LLM lee) se asumen copiables; solo los P1 se protegen con cifrado. |
| S32 | Ferimenty se distribuye fuera de la Mac App Store (sin App Sandbox obligatorio). |
| S33 | El riesgo de reinstalación (cuota nueva por `install_id` nuevo) se acepta; el tope de 5 altas por hash de IP y día, la prueba de trabajo y la atestación de versión lo acotan (DD-1). |
| S34 | El tope de lease es 35 días y la gracia premium 3 días (DD-2, propuestas del dueño y de este plan). |
| S35 | La IP con hash usa TTL de 24 h (login e instalaciones) y 7 d (referidos); retención corta aprobada por el dueño (DD-5). |
| S36 | La lista de registro tiene cupo de 50 y la web abre con 10 usuarios activos a la vez (DD-6). |
| S37 | Los topes mensuales de referidos (3 pases al mes; 10 canjes elegibles al mes) y las 5 altas por hash de IP son valores iniciales calibrables [D]. |
| S38 | **Cálculo de neto:** IVA del 16 % sobre todas las comisiones de Stripe y PayPal (supuesto prudente, no verificado) y mezcla de tarjetas 25 % México / 50 % EE. UU. / 25 % otros LATAM ([21](21-pagos-latam-usa-y-fiscal.md) §1.2) [ESTIMACIÓN]. |
| S39 | El contador cuesta ~USD 30/mes (MXN 540), sin base, y es opcional en el cálculo; un contador sigue siendo necesario aunque se use solo PayPal ([21](21-pagos-latam-usa-y-fiscal.md) §5) [ESTIMACIÓN]. |
| S40 | Precios MXN 35 (mensual) y MXN 269 (anual) para tarjetas mexicanas, sin descuento por país en el resto de LATAM (el mínimo viable es ~USD 1.50 por la tarifa fija). |
| S41 | Reembolso discrecional del anual con comisión retenida de ≈ 7 % (rango 6-9 %, §10.9); los porcentajes de descontentos y disputas de [22](22-politica-reembolsos-y-piratería-análisis.md) §5.3 (8 %, 70 % piden reembolso) son hipótesis sin datos [ESTIMACIÓN]. |
| S42 | Escala de baja: aviso de 7 días, suspensión de hasta 14 días, apelación de 30 días resuelta en 10 días hábiles, antifraude 24 meses: plazos propuestos [D, [J]]. |

---

## 16. Preguntas que solo el dueño puede responder

Catálogo de las preguntas con su texto completo. **La lista vigente, con recomendación y con quién espera cada una, está al inicio del documento** («Preguntas abiertas del dueño»).

| # | Pregunta |
|---|---|
| Q1 | ¿En qué país y con qué entidad fiscal (persona física o empresa) se abrirá Stripe? Define comisiones, impuestos y si se vende en la UE. **Recomendación del [21](21-pagos-latam-usa-y-fiscal.md):** México, persona física con actividad empresarial (la persona moral no es obligatoria), con PayPal micropagos como segundo método; además: ¿el alta fiscal (RFC) ya está hecha y habrá contador? |
| Q2 | **[CERRADA por DD-3: UTC.]** ~~¿El día de cuota es por zona horaria del usuario o UTC?~~ |
| Q3 | ¿Confirmas los precios 1.99 mensual / 14.99 anual, o prefieres 2.49-2.99 por la tarifa fija? (El [21](21-pagos-latam-usa-y-fiscal.md) recomienda 1.99 / 14.99: el mínimo viable es ~USD 1.50.) |
| Q4 | ¿Divisa única en USD, o precios locales? (Recomendación: USD global y MXN 35 / 269 para tarjetas mexicanas; Europa solo con el IVA UE resuelto.) |
| Q5 | **[CERRADA por DD-4: del invitado.]** |
| Q6 | **[CERRADA por DD-6]**, con el umbral nuevo de §6.8 (≥ 40 de 50 cupos y ≥ 25 pagantes). |
| Q7 | **[CERRADA por DD-1 y DD-6]**: un solo host en Fase A; la app local no exige cuenta en gratis (sí en premium). |
| Q8 | **[CERRADA por DD-8 y DD-11: [`legal/politica-de-reembolsos-y-bajas.md`](legal/politica-de-reembolsos-y-bajas.md) y [22](22-politica-reembolsos-y-piratería-análisis.md); aprobada como propuesta, pendiente del abogado.]** ¿Política de reembolsos (propuesta: 7 días del primer cobro) y de baja por piratería (propuesta: sin reembolso por fraude demostrado; aviso previo salvo abuso grave)? |
| Q9 | **[CERRADA por DD-5 y DD-10 (máscara de integridad con límites, §10.8).]** ¿Apruebas el cambio de política de privacidad: IP hasheada con sal rotativa y TTL de 24 h / 7 d, y banderas de manipulación del cliente (RE-17) sin IP? |
| Q10 | ¿Turnstile (tercero) o ALTCHA (autoalojado)? |
| Q11 | ¿En qué países se vende al inicio (afecta impuestos)? (Recomendación: México y EE. UU., más los que autorice el contador.) |
| Q12 | ¿Quién custodia la llave raíz de firmas (offline, idealmente en llave de hardware)? |
| Q13 | **[ABSORBIDA por CA-7, «Firma: decisión pendiente».]** ¿Contratas la cuenta Apple Developer (99 USD al año, persona física con nombre legal exacto) para Developer ID y notarización en macOS, y cuándo? |
| Q14 | **[ABSORBIDA por CA-7.]** ¿Cómo se firma Windows? Azure Artifact Signing **no está disponible para una persona física en México**; rutas: Microsoft Store (MSIX) u OV (~100-300 USD al año). Va después de macOS. |
| Q15 | ¿Qué tolerancia a la piratería aceptas (p. ej. % de ingresos) y cuándo se activa la escalada (doc 19 §10, F3)? |
| Q16 | ¿El MCP por stdio por defecto y HTTP solo opcional con TLS? Recomendación: sí. |
| Q17 | ¿Presupuesto para un pentest externo tras la fase de endurecimiento (doc 19 F2)? Recomendación: sí. |
| Q18 | ¿La web expondrá MCP? Recomendación: solo UI al principio; si lo expone, OAuth 2.1 y los controles MCP-xx. |
| Q19 | Decidir **CA-1, CA-3, CA-4 y CA-6** (sección «Contradicciones abiertas»): A o B en cada una (CA-2, CA-5 y CA-7 cerradas por DD-2, DD-10 y DD-9). |
| Q20 | Precios y topes de los dos planes web (limitado e ilimitado, §6.8, CA-6): ¿el limitado con 20 créditos al mes o con otro tope? **PENDIENTE, no bloqueante (2026-11-20):** el dueño pidió ver las alternativas B y C de §6.8 (B: un solo plan web de pago más gratis 1 video/día; C: limitado con 6 videos/día literales a ≥ USD 5.99); se decidirá al abordar la versión web. |
| Q21 | ¿Umbral para rentar el VPS: 25 pagantes y 40 de 50 cupos (recomendado) o el equilibrio de la Fase W, 41 pagantes sin firma o 47 con Apple Developer (§6.5, §6.8)? |
| Q22 | ¿Quién prueba la app en Windows y cuándo (X6, criterio f)? |
| Q23 | **[CERRADA por DD-10]** ¿La telemetría se limita al resultado binario de integridad? Respuesta: no; se guarda la máscara de bits con los límites de §10.8. |
| Q24 | ¿Se conserva `huella_tarjeta_hmac` para detectar autoreferidos aunque no esté en la lista de datos mínimos (§10.8)? |
| Q25 | **[CERRADA por DD-11: aprobada como propuesta, sujeta a abogado]** ¿Apruebas la política de reembolsos y bajas de [22](22-politica-reembolsos-y-piratería-análisis.md) y del [borrador](legal/politica-de-reembolsos-y-bajas.md) (garantía de 7 días sin penalización, sin reembolso después, anual días 8-30 discrecional con ≈ 7 %, escala de baja con dos señales y apelación de 30 días)? «No reembolsar nunca» es inviable (§10.9). |
| Q26 | ¿Cuáles son el titular, el domicilio, la jurisdicción y los correos (contacto, privacidad, reembolsos, seguridad, derechos de autor) para completar los `[POR COMPLETAR]` de los textos legales? |

---

## 17. Fuentes y fechas

La integración de las decisiones del dueño (2026-11-19) no consultó fuentes web nuevas: las cifras nuevas son [ESTIMACIÓN] derivadas de las de este documento y de 03, 10 y 05; las afirmaciones de plataforma [PREVIO] (SAPI5, comportamiento de Gatekeeper y SmartScreen) no se verificaron.

Leídas el **2026-11-19**: stripe.com/mx/pricing, stripe.com/us/pricing, stripe.com/ie/pricing, docs.stripe.com/currencies, mongodb.com/docs/atlas/reference/free-shared-limitations, mongodb.com/pricing, paddle.com/pricing, lemonsqueezy.com/pricing, polar.sh/docs/merchant-of-record/fees, developers.cloudflare.com/turnstile y /turnstile/plans, resend.com/pricing. Las páginas se leyeron con un extractor automático: reconfirmar antes de cobrar. Pendientes de verificación: precios de VPS pequeños, IVA sobre comisiones de Stripe México, Atlas Flex (backups, regiones), ALTCHA, obligaciones fiscales por país.

**Pagos, fiscal y firma** (todas leídas o consultadas el 2026-11-19; detalle, marcas y fuentes secundarias en [21](21-pagos-latam-usa-y-fiscal.md) §7): support.stripe.com (requisitos de cuenta en México); paypalobjects.com/marketing/ua/OA/merchant-fees/es-MX-052826.pdf (actualizado 2026-05-28); páginas de tarifas de PayPal MX y EE. UU. (403: solo extractos de buscador); developer.apple.com/programs/enroll; learn.microsoft.com (opciones de firma de código, actualizada 2026-11-10); polar.sh/docs; docs.stripe.com/payments/oxxo; cabforum.org y knowledge.digicert.com. Secundarias sin confirmar en oficial: blogs contables sobre RESICO, umbrales de nexo de EE. UU., IVA digital en LATAM, cierre de Lemon Squeezy, Stripe Managed Payments, Small Business Program de Apple, Gatekeeper en Sequoia, precio de Certum. **Datos no verificados que condicionan decisiones:** tarifa real de PayPal México y su micropago; reservas de PayPal; IVA sobre comisiones; SPEI/MSI en suscripciones; elegibilidad de México en Managed Payments; precio y plazo de la inscripción de Apple en México; precio real del certificado OV; compatibilidad MSIX de la app. Documentos internos usados: 19 (controles LIC, MCP, RE; fuentes y verificaciones propias en su §14), 03 (videos por hora), 05 (§0, 3.16, 6.3, 10, 11), 06 (AUT, ADM, PRX, CUO, IPC, LOG), 10 (§1, 3), 11 (§3, 7, 12), GUION-ESFUERZO, ESCENAS-DOS-ETAPAS, 15-17.
