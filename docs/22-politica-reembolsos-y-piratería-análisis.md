# 22 - Política de reembolsos y baja por piratería: análisis y recomendación

> **NO ES ASESORÍA LEGAL.** Es investigación y diseño de política para que un abogado ([J]) la revise antes de publicar. Alcance: solo documentación; no se tocó código ni los documentos legales existentes. Fecha: **2026-11-20**. Entregable hermano: [borrador de la política](legal/politica-de-reembolsos-y-bajas.md). Parte de [09](09-legal-menores-y-terminos.md), [13](13-procedimientos-menores-y-denuncias.md), [18](18-plan-suscripcion-referidos-y-proteccion.md) (§6.1, §9.3, §9.11, §10.6, S14, Q8), [19](19-antiingenieria-inversa-y-mcp.md) (LIC-15, QP-04) y [05](05-modelo-datos-mongodb.md) (§3.20-3.21).
>
> Marcas: **[VERIFICADO fuente, fecha]** = página oficial o resumen oficial leído en esta sesión. **[SECUNDARIO]** = despacho, prensa o blog (no oficial). **[ESTIMACIÓN]** = cálculo o supuesto propio. **[PREVIO]** = conocimiento previo sin re-verificar. **[NO VERIFICADO]** = no se pudo confirmar. **[J]** = decide o revisa un abogado.
>
> **Aprobación del dueño (2026-11-20, DD-11 del [doc 18](18-plan-suscripcion-referidos-y-proteccion.md)):** esta propuesta fue aprobada como propuesta (Q25 cerrada), sujeta a revisión de un abogado.
>
> **Estado de la integración (2026-11-20):** el plan gratis anónimo por `install_id` y el lease premium de hasta 35 días son decisiones del dueño (DD-1, DD-2) ya recogidas en el [doc 18](18-plan-suscripcion-referidos-y-proteccion.md) (§7.5, §9.7bis); la ejecución técnica de reembolsos, avisos y bajas está en su §10.9, y los cambios de §10 de este documento se aplicaron a los borradores legales y al doc 05. El [doc 21](21-pagos-latam-usa-y-fiscal.md) se leyó e integró: sus comisiones netas (§1.3) confirman la penalización de costo de ≈ 7 % (6.3-9.2 % en el anual). Pendiente: la aprobación del dueño (18 Q25).
>
> **Segunda tanda del 2026-11-20 (DD-12 y DD-13 del doc 18):** (1) el premium local y el MCP del premium **no tienen cuotas** (DD-12): «evadir cuotas» solo aplica al plan gratis y a los créditos de la web, y el anti-abuso del premium se limita a revocación, dispositivos, licencias compartidas y lease; (2) la cuenta y el cobro ocurren **solo en el sitio web** (DD-13): la solicitud de reembolso, la cancelación y las aceptaciones de pago se hacen en la web, la app solo abre el sitio oficial y consulta el estado, y las casillas (§8) se muestran allí.

## 1. Recomendación en una pantalla

| Decisión | Recomendación | Por qué (resumen) |
|---|---|---|
| ¿Reembolsar "no me gustó"? | **Solo en el primer cobro y dentro de 7 días, sin preguntas.** Después, **no**: se cancela y no se cobra más | A 1.99 USD una disputa cuesta 7.5 a 8.7 veces el cobro; el reembolso solo pierde el cobro. El plan gratis ya es la prueba |
| ¿Con penalización? | **No en la ventana de 7 días** (ni donde hay derecho legal). **Sí, como recuperación de costo** (comisión real de la pasarela, **≈ 7 %** en anual) en el reembolso discrecional anual de los días 8 a 30 | Una penalización de ≈ 19 % en mensual ahorra 0.38 USD pero sube la probabilidad de disputa (cuesta ≥ 15 USD) y choca con normas de consumo irrenunciables |
| Ventana | **7 días naturales**; **México: lo mayor entre 7 naturales y 5 hábiles**; **Argentina 10 días**; **UE/Reino Unido 14 días**; Brasil 7 | Cubre los mínimos legales sin pedir renuncias ineficaces |
| Cancelación | **Un clic, acceso hasta fin del período, sin penalización** | Lo exige o lo recomienda la norma en México, la UE, California y Stripe |
| Aviso de renovación | **7 días antes (mensual) y 30 días antes (anual)** con monto y fecha | México exige ≥ 5 días naturales (LFPC art. 76 Bis); California exige aviso en plazos anuales |
| Fallo atribuible | **Crédito de días o reembolso proporcional** | Es exigible por ley y barato |
| Piratería | **Escala graduada (aviso, suspensión, baja), dos señales más revisión humana, apelación; sin reembolso solo en fraude demostrado**; reembolso proporcional si la baja no se demuestra | Proporcionalidad y cláusulas abusivas; protege reputación y privacidad |

**Respuesta a la preferencia del dueño:** "no reembolsar nunca" es **legalmente inviable** en varias regiones y **más caro** en promedio (§5). "Reembolsar con penalización" es **inferior** a "reembolsar completo en 7 días y no después" en la ventana inicial. Lo que sí es defendible es **no reembolsar por insatisfacción después de la ventana** y usar penalización de costo **solo** en el reembolso discrecional del anual.

## 2. Marco legal por jurisdicción

Fuentes del 2026-11-19 y 2026-11-20 salvo indicación.

| Jurisdicción | Retracto / reembolso | Suscripciones y renovación | Qué hacer | Estado de la evidencia |
|---|---|---|---|---|
| **México** (LFPC; PROFECO) | Art. 56: revocar sin responsabilidad en **5 días hábiles** desde la entrega o la firma, en compras a distancia. Para servicios, la PROFECO indica que tras los 5 días y dentro de los primeros **10 días hábiles** sin prestarse el servicio, hay reintegro. Posible excepción si el servicio se presta dentro de 10 días hábiles | **Reforma del DOF 12-dic-2025** (vigor 13-dic-2025, sin periodo de adaptación) que añade las **fracciones VIII y IX al art. 76 Bis**: informar de forma clara, destacada y accesible los **cobros automáticos** (periodicidad, monto y fecha), **consentimiento expreso e informado**, **aviso con ≥ 5 días naturales** antes de renovar con cancelación sin penalización y **cancelación inmediata**. Multas hasta 3 millones de pesos (prensa) | Ventana ≥ 7 días naturales o 5 hábiles; aviso 7 días; cancelación en un clic; no confiar en renuncias (derechos irrenunciables [PREVIO]) | **[VERIFICADO DOF 5775999, 2026-11-19]** texto de las fracciones y vigor. **[VERIFICADO gob.mx/profeco, 2026-03-17 y 2026-09-20]** plazos de aviso y art. 56. Excepción de servicios, multas y **art. 56 sobre servicios digitales**: **[SECUNDARIO]**. **NOM-247-SE-2021 no regula suscripciones**: trata de inmuebles; la premisa del encargo es incorrecta |
| **UE** (Directiva 2011/83) | **14 días**. Contenido digital no en soporte: se pierde si hay **consentimiento expreso previo, reconocimiento de la pérdida y confirmación** (art. 16(m), tras la Directiva 2019/2161). Si pides inicio del servicio durante los 14 días, pagas un **importe proporcional** (art. 14(3)). **TJUE C-234/25 (9-jul-2026):** un servicio de streaming "dinámico" es **servicio digital**, no contenido digital, y **queda fuera** de la excepción 16(m) | **Botón/función de desistimiento** (art. 11a, Directiva 2023/2673) aplicable desde **19-jun-2026**; transposición desigual por país | Para Europa (opcional): 14 días + proporcional. Si Ferimenty premium (licencia, tickets, referidos) se considera servicio, **no cabe contar con la renuncia**; ofrecer el botón de desistimiento | **[VERIFICADO EUR-Lex 2011/83 y C-234/25, 2026-11-19]**. Botón y transposiciones: **[SECUNDARIO]** (despachos) |
| **Reino Unido** | 14 días de cancelación a distancia (Consumer Contracts Regs) [PREVIO]. Régimen de suscripciones de la DMCCA **aún no vigente**; inicio esperado a inicios o primavera de **2027**; borrador de reglamento en Parlamento (oct-2026) | Recordatorios y 14 días de enfriamiento tras la renovación cuando entre en vigor | Diseñar ya el aviso y el reenfriamiento; **no depender de fechas** | **[SECUNDARIO]** (Taylor Wessing, Wiggin; fecha inestable) **[NO VERIFICADO]** |
| **EE. UU. federal** | Sin retracto general para suscripciones | **ROSCA**: revelar términos esenciales antes de pedir los datos de pago, **consentimiento informado expreso** y **mecanismo simple** de cancelación. La regla **"click to cancel" de la FTC (2024) fue anulada** por el 8.º Circuito el **8-jul-2025**; la FTC reinició la regla (ANPRM, comentarios hasta 13-abr-2026) y aplica ROSCA y la Sección 5 | Mismo estándar de consentimiento, aviso y cancelación | **[SECUNDARIO]** (Jones Day 2026-05; Kirkland 2025-07; Gibson Dunn 2026-02). La página oficial de la FTC consultada no desarrolló §8403 |
| **California** | Sin retracto general | **Ley de Renovación Automática (AB 2863)**: consentimiento afirmativo expreso de las condiciones de renovación, **cancelación en línea** si se contrató en línea, conservar la prueba **3 años o 1 año tras terminar**, aviso previo en plazos de un año o más; aplica a contratos desde **1-jul-2025**. El incumplimiento puede considerar el servicio un **regalo incondicional** [PREVIO] | Casilla propia de renovación, cancelación en línea, aviso anual de 30 días | **[SECUNDARIO]** (Cooley, Sheppard Mullin, bloques legales). Ventanas exactas del aviso: **fuentes discrepan**; **[J]** |
| **Brasil** | CDC art. 49: **7 días** corridos, sin justificar, contratación fuera del establecimiento; devolución de lo pagado con corrección | Normas de consumo e Idec/Procon [PREVIO] | Ventana de 7 días corridos | **[SECUNDARIO]** (Migalhas, Jusbrasil). El sitio del Planalto bloqueó la consulta. Jurisprudencia del STJ citada por blogs: **[NO VERIFICADO]** |
| **Argentina** | Ley 24.240 art. 34: **10 días corridos**, **irrenunciable**; **Res. 424/2020**: **botón de arrepentimiento** en la página inicial, sin registro, código de confirmación en **24 h** | Sanciones de la Ley 24.240 | Si se vende en Argentina: botón y 10 días | **[VERIFICADO infoleg Res. 424/2020, 2026-11-19]** (arts. 1 y 2, fechas). Art. 34 sobre irrenunciabilidad: **[SECUNDARIO]**. Vigencia actual: **[NO VERIFICADO]** |
| **Chile** | Ley 19.496 art. 3 bis b: **10 días**; en servicios, **antes de que se preste** y devolución de lo no prestado | — | Probable excepción para servicio ya iniciado; reembolso proporcional | **[SECUNDARIO]** (SERNAC, SUSESO, Conadecus). Hábiles o corridos: **fuentes discrepan** **[NO VERIFICADO]** |
| **Colombia** | Ley 1480 art. 47: **5 días hábiles**; excepción para **servicios cuya prestación empezó con acuerdo del consumidor** | — | Probable excepción; ofrecer 7 días igual | **[SECUNDARIO]**. Plazo de devolución (30 o 15 días por la Ley 2439/2024): **[NO VERIFICADO]** |
| **Perú** | **Fuentes contradictorias** sobre si hay derecho de arrepentimiento general (7 días) en compras en línea | — | Tratar la garantía de 7 días como **promesa vinculante** | **[NO VERIFICADO]** (blogs); la propuesta de Indecopi de 15 días tiene más de 5 años |

Conclusión legal: con **7 días** más los plazos de México (5 hábiles), Argentina (10) y UE/Reino Unido (14) se cubre lo exigible; la renuncia al retracto **solo ayuda** donde la ley la reconozca (Colombia y Chile por el servicio iniciado; UE solo si es contenido digital con las tres condiciones y la C-234/25 la debilita para servicios).

## 3. Cuándo la ley obliga a reembolsar de todos modos

- **Cobro no autorizado, duplicado o posterior a la cancelación:** [PREVIO] universal; en México además LFPC art. 76 Bis VIII (consentimiento expreso).
- **Renovación sin aviso** o con otro precio: México (aviso de 5 días naturales); California; UE/Reino Unido (información precontractual).
- **Falla grave o no conformidad del servicio digital:** UE Directiva 2019/770 (remedios, reducción de precio o terminación) [PREVIO]; México y otros por la legislación de consumo [PREVIO].
- **No entrega o servicio no prestado:** México (PROFECO: reintegro si no se presta en 10 días hábiles).
- **Menores:** el contrato con un menor es anulable [PREVIO]; el doc 09 fija MVP solo 18+; recomendado reembolsar al pagador lo no consumido (sección 7.5 del borrador) [J].

## 4. Comparables y pasarelas

### 4.1 Empresas

| Empresa | Reembolso | Cancelación | Evidencia |
|---|---|---|---|
| **Spotify** | **Sin reembolso por períodos parciales**; reembolso prorrateado solo si Spotify descontinúa el plan | Cancelas cuando quieras; efectivo **al final del período** | **[VERIFICADO spotify.com/us/legal/end-user-agreement, actualizado 2026-09-04, leído 2026-11-20]**. No trae texto del desistimiento de la UE en esa página |
| **JetBrains** | **7 días** (mensual) y **30 días** (anual) desde la compra; **IA y créditos de IA no reembolsables**; UE: **14 días** en compras electrónicas | Efecto al siguiente vencimiento; sin reembolso del ciclo; reembolso prorrateado si termina antes por sus términos | **[VERIFICADO sales.jetbrains.com artículo 115000913704, 2026-11-19]**; términos v30 (mayo 2026) **[SECUNDARIO]** |
| **Notion** | **Completo, no prorrateado**: **3 días** (mensual) o **30 días** (anual); UE **14 días** en mensual | — | **[VERIFICADO notion.com/pricing, 2026-11-20]** (texto de la ventana) |
| **Figma** | Planes pagados **no reembolsables** en general; anual sin reembolso salvo cambios de precio o excepciones; revisan caso por caso | Anual: avisar 30 días antes del fin del plazo | **[VERIFICADO figma.com/legal/renewal-and-cancellation, 2026-11-20]** (aplica a planes de organización anuales; no cubre planes mensuales) |
| **Adobe** | **14 días** completos en el anual; **tarifa de cancelación temprana (50 % de lo restante)** en anual pagado mensual; multa de **150 millones de dólares** por ocultarla | — | **[SECUNDARIO]** (blogs y el caso DOJ); la página oficial de Adobe devolvió 403. **[NO VERIFICADO]** |
| **Apps de macOS (Paddle, venta directa)** | Ventanas de **24 h a 30 días**; **Mac App Store** reembolsa Apple; con **Paddle** (MoR) el reembolso es un "ajuste" que aprueba Paddle | — | **[SECUNDARIO]** (páginas de indies: FIPLAB 14 días, MacZones 30, hora 24 h). No se verificaron MacPaw, Sketch ni Pixelmator |

Lectura: la **norma de industria** para precios bajos es **ventana corta (3 a 30 días) sin prorrateo** y **cancelación al final del período**. Adobe es el contraejemplo: la penalización por cancelar costó una acción regulatoria; en México la fracción IX del art. 76 Bis la prohíbe.

### 4.2 Pasarelas

| Tema | Stripe | PayPal |
|---|---|---|
| Comisión de disputa | **USD 15** (EE. UU.), **MXN 150** (México), **EUR 20** (Irlanda; contestar: otros EUR 20, reembolsable si se gana) | **[SECUNDARIO]** 15 USD estándar y 30 de alto volumen (≥ 1.5 % de disputas y > 100 ventas); otro blog cita 20 USD. **El Acuerdo de usuario no se pudo leer (403): [NO VERIFICADO]** |
| ¿Se devuelven las comisiones al reembolsar? | **No** se devuelven las comisiones de procesamiento del cobro original **[VERIFICADO docs.stripe.com/refunds, 2026-11-20]**. Las **anulaciones inmediatas** (reversal) no retienen comisión | — |
| Efecto de reembolsar antes de la disputa | Los programas de monitoreo **no descuentan** reembolsos; si se reembolsó antes de la disputa puede responderse, pero el emisor tal vez no vio el reembolso. **Alertas tempranas de fraude (EFW) cuentan** para VAMP | — |
| Umbrales | VAMP de Visa: **no conforme** con **5 casos y 0.5 %**; **excesivo** desde **1.5 % y 1500 casos** (EE. UU., UE, LAC); Mastercard ECM desde **1.5 % y 100 casos** **[VERIFICADO docs.stripe.com/disputes/monitoring-programs, 2026-11-20]** | — |
| Guía de Stripe para suscripciones | **Botón de cancelación en la app**, condiciones claras antes del cobro, **casilla de aceptación de facturación**, recordatorio antes de la prueba, **reembolso completo o prorrateado si se cancela el día antes**, recordatorios **7 días antes del anual y 2-3 días antes del mensual** | Pueden abrir disputas hasta 180 días; la cobertura al vendedor de bienes intangibles y suscripciones **no está claramente garantizada [SECUNDARIO]** |
| Recordatorios incorporados | Correos de renovación y de fin de prueba; **el de mensual a 2-3 días no alcanza los 5 días naturales de México**: configurar ≥ 5 (se recomienda 7) **[VERIFICADO docs.stripe.com/billing/revenue-recovery/customer-emails, 2026-11-20]** | — |

## 5. Cuantificación (USD; Stripe EE. UU.; cálculo propio sobre las comisiones del doc 18 §6.1)

### 5.1 Costo unitario

| | Mensual 1.99 | Anual 14.99 |
|---|---|---|
| Comisión total (Stripe + Billing + Tax) | **0.382** (19.2 %) | **0.915** (6.1 %) |
| Neto | 1.608 | 14.075 |
| Reembolso completo: pérdida de caja | **0.382** (comisión no devuelta) | 0.915 |
| Disputa: sale de caja | **15.00 + 0.382** (cobro y comisión de disputa); total **17.37** = **8.7×** el cobro; la comisión sola = **7.5×** | **15.00 + 0.915**; total **30.91** = **2.1×** |
| Cuenta México (MXN 150 ≈ USD 8.33 a 18 MXN/USD) | 4.2× el cobro solo en comisión; **5.3×** en total | — |
| Comisión no devuelta con la cuenta México ([21](21-pagos-latam-usa-y-fiscal.md) §1.3) | **0.29** (tarjeta MX) a **0.35** (EE. UU.) | **0.94** (6.3 %) a **1.38** (9.2 %) |
| Cuenta Irlanda (EUR 20 ≈ USD 23) | 11.6× / **12.7×** | — |

Equivalencia con el rango del encargo ("7 a 10 veces"): **se confirma para EE. UU. (7.5 a 8.7×)**; México baja a ≈ 4 a 5×; Irlanda sube a ≈ 12×.

### 5.2 Punto de equilibrio: reembolsar vs negar

Cuando un usuario descontento pide el reembolso, **reembolsar cuesta el cobro (1.99)**; **negar cuesta `p × (cobro + comisión de disputa)`** (no se contesta una disputa de 2 dólares). Reembolsar conviene si **p > cobro / (cobro + comisión)**:

- **Mensual:** `1.99 / 16.99` = **11.7 %** (cuenta México 19.3 %; Irlanda 8.0 %).
- **Anual:** `14.99 / 29.99` = **50 %**: negar el anual sale más barato en caja salvo disputas casi seguras. Por eso el anual tiene ventana de 7 días, pero **no hay reembolso garantizado** después, solo el discrecional con costo recuperado.

### 5.3 Escenario por 1,000 nuevos pagantes mensuales

Supuestos **[ESTIMACIÓN, sin datos del producto]**: **8 %** queda descontento en la primera semana (80 personas). Probabilidades de pedir reembolso y de disputar si se les niega: las de la tabla. **Estos porcentajes deben medirse con datos reales; no son evidencia.**

| Política | Reembolsos | Disputas | Costo (USD) | Por pagante | Tasa de disputas |
|---|---|---|---|---|---|
| A. Sin reembolso salvo ley (disputa 20 % de los negados) | 0 | 16 | **271.8** | 0.272 | **1.6 %** |
| B. **7 días completo** (pide 70 %, disputa 5 % del resto) | 56 | 1.2 | **131.8** | **0.132** | **0.12 %** |
| C. 7 días con penalización 20 % (pide 55 %, disputa 12 %) | 44 | 4.3 | 143.4 | 0.143 | 0.43 % |
| D. 30 días completo (pide 85 %, disputa 3 %) | 68 | 0.4 | 141.4 | 0.141 | 0.04 % |

Sensibilidad de A: con 5 % de disputas el costo baja a 68 (0.068 por pagante, mejor que B); con 10 % es 135.9 (≈ B); con 20 % o más, A es claramente peor. **La conclusión depende de `p`**: como el costo de B es bajo y estable, y A tiene cola de riesgo (tasas de disputa visibles para la pasarela), **B es la opción prudente**. La penalización C **no gana**: ahorra 0.38 por reembolso pero provoca más disputas, y una tasa de 1.6 % en A cruza el umbral excesivo de VAMP si el volumen llega a 1500 casos [ESTIMACIÓN: poco probable al inicio].

Con volúmenes pequeños, **cinco disputas en un mes ya alcanzan el umbral "no conforme" de VAMP si equivalen a ≥ 0.5 % de los pagos** (hasta ~1000 pagos al mes) [VERIFICADO el umbral; el efecto práctico es ESTIMACIÓN]. Es otra razón para no negar de plano.

### 5.4 Penalización: cuándo sí y cuánto

- **En la ventana legal o de garantía:** **0 %.** En México el retracto es "sin responsabilidad alguna" (art. 56), en Argentina es irrenunciable y sin cargos, en Brasil devuelve todo, en la UE solo cabe un importe proporcional por uso y solo si pediste el inicio inmediato (art. 14(3)).
- **Reembolso discrecional del anual (días 8 a 30):** devolver lo **proporcional no usado menos la comisión real** (**≈ 6 a 9 %** según tarjeta, país y conversión; doc 18 §6.1: 6.1 %, 6.9 %, 7.6 %, 9.2 %). Se propone **7 %** como cifra de referencia [POR COMPLETAR/J].
- **Nunca** cobrar penalización por **cancelar** (LFPC art. 76 Bis IX; riesgo Adobe).
- **"Reembolsar sin discutir en 7 días"** frente a disputas: en mensual el costo máximo del reembolso es 1.99 contra 17.37 de la disputa (relación **1 a 8.7**).

## 6. Estructura recomendada (qué minimiza riesgo sin ser abusiva)

1. **Prueba real = plan gratis** (4 videos al día, sin tarjeta): no hay conversión automática de prueba a pago, lo que evita las reglas de "prueba gratuita con renovación" (aviso de fin de prueba).
2. **Aviso claro antes del pago**: plan, precio, moneda, periodicidad, fecha del primer cobro, renovación automática y cómo cancelar; casilla propia de autorización de renovación; recibo por correo en cada cobro; **descriptor** reconocible.
3. **Aviso previo a la renovación**: mensual **7 días** antes (mínimo legal en México: 5 naturales); anual **30 días** antes. Cuesta un correo por mes por pagante; si el presupuesto de correo del doc 10 es ajustado, **ofrecer el mensual con aviso 7 días**; no se puede omitir.
4. **Cancelación en un clic** con acceso hasta el fin del período, **sin pantallas obligatorias de retención** (solo opcionales); se hace **en la web** (Cuenta > Suscripción o Customer Portal) y el botón de la app solo la abre (DD-13).
5. **Garantía de 7 días** (primer cobro, un reembolso por cuenta, método de pago e `install_id`), con mínimos locales.
6. **Sin reembolso por insatisfacción** después, con excepciones de ley y falla.
7. **Reembolso o crédito proporcional por falla atribuible** (criterios medibles: más de 48 h seguidas o 3 veces).
8. **Disputas:** suspender Premium, aportar evidencia (aceptación con fecha, versión y huella; uso; avisos), **no** acusar de piratería.
9. **Renuncia expresa de retracto** donde la ley la permita (casilla de ejecución inmediata), **sin depender de ella**.

## 7. Baja por piratería: diseño y ejecución

**[C1, contrato provisional]** Rutas de reembolso (H-15): `garantia_7d`, `discrecional_anual`, `renovacion_olvidada_anual` (**deshabilitada por defecto, PD-12 pendiente del dueño**), `legal`, `falla`, `menor`, `cierre_cuenta`; el reembolso se ancla en la factura o el cargo, no en el correo. La ejecución técnica de una baja revoca por `jti`/`did`/`kid` en FRV1 y sube `rev_epoch`.

### 7.1 Conductas
Manipular o parchear el binario o la licencia; compartir, revender o alquilar licencias o cuentas; forjar tickets o códigos; abusar de referidos con cuentas falsas; extraer o redistribuir activos protegidos; evadir las cuotas del plan gratis o de los créditos de la web por MCP o automatización (el premium local no tiene cuotas, DD-12); fraude de pago. **No es piratería**: dispositivos propios dentro del límite, fallos técnicos y la investigación de buena fe (§10 del borrador).

### 7.2 Proceso graduado
Observación (sin efecto), **aviso con plazo de 7 días**, **suspensión (14 días)** con bloqueo del `install_id` y la cuenta y acceso a los datos del usuario, y **baja** con revocación (inmediata en casos flagrantes). **Dos señales independientes más revisión humana** antes de la baja; las banderas RE-17 de la telemetría (doc 18 §9.11) **no bastan solas** (privacidad y proporcionalidad). **Apelación en 30 días**, resuelta por otra persona en 10 días hábiles.

### 7.3 Dinero pagado
**Sin reembolso solo si la conducta está demostrada** (coherente con LIC-15 y la propuesta del doc 18 Q8). Si la baja no se demuestra o se revoca en apelación: reembolso proporcional o días. En cláusulas con consumidores de la UE, **retener lo pagado por servicios no prestados puede ser abusivo** (Directiva 93/13, anexo) [PREVIO]; por eso la cláusula se limita al fraude flagrante [J].

### 7.4 Datos para evitar la reincidencia
HMAC del correo, del `install_id` y la huella de pago si el procesador la entrega, más el código del motivo y la fecha, **24 meses** (igual que el bloqueo de re-registro por menores del doc 09) [J]; base: **interés legítimo en prevenir fraude** (RGPD art. 6.1.f y considerando 47 [PREVIO]); **sin IP**. Debe aparecer en la política de privacidad y cruzar con el registro del doc 18 §10.1 (hash de IP): hoy el doc 18 define "hash de IP" para registro y límites, y la política de aceptaciones dice **sin IP**: **resuelto**: el dueño aprobó el hash de IP con sal rotativa de 24 h o 7 días para límites de tasa (DD-5), pero el antifraude de bajas **no usa IP** y el registro de aceptaciones tampoco (18 §10.1 y §10.9).

### 7.5 Ejecución técnica y lease
- **Doc 18 (gratis):** licencia `FRL1` de **48 h**, renovación al arrancar y cada 12 h; gracia de **72 h**; el gratis no genera sin red. Revocar (lista firmada con `rev_epoch`) **detiene tickets y llaves**.
- **Decisión del dueño DD-2 (lease premium de hasta 35 días, adoptada en el 18 §9.7bis):** el lease permite **generar sin conectarse hasta 35 días**, así que la ventana de uso tras una baja sube a **≈ 35 días de valor** (≈ 1.99 USD en mensual; 14.99/12 ≈ 1.25 en anual) por cuenta revocada. Es **un costo acotado** frente a una disputa, pero **no despreciable** si hay reventa masiva. Mitigaciones: (a) mantener ticket en línea por video y usar el lease solo para la interfaz: **no adoptada** (DD-2 permite generar sin conexión); (b) en una **baja o reembolso, la revocación entra al lease** al primer contacto: **adoptada** (18 §10.9); (c) lote de tickets prefirmados: **descartada** por DD-2; (d) acotar `exp` del lease a **7 días** en cuentas con banderas: **adoptada** (18 §9.7bis); (e) comunicar que **la baja rige desde la fecha informada** aunque el lease no se haya enterado (borrador 10.7.2).
- **Reembolso ↔ revocación:** un reembolso debe **terminar Premium y revocar la licencia** (`premium_hasta` = fecha del reembolso y entrada en la lista de revocación). Sin eso, el usuario "reembolsa y sigue usando" hasta 35 días. Es un cambio al doc 18 (§10.6, estado "Reembolsada").
- **Free anónimo (`install_id`):** el bloqueo es del `install_id`; no hay correo para avisar. Mostrar el aviso **en la app** y permitir apelar desde un formulario con el código de aviso. Un `install_id` es **dato personal seudónimo** (hay que declararlo en la privacidad).

### 7.6 Compatibilidad con menores y voz clonada
- **Menores (doc 09 §6, doc 13):** menor detectado = suspensión inmediata, revisión en 72 h máximo y borrado; **no** entra en la escala de piratería y **sí** reembolsa lo no consumido al pagador [J].
- **Voz (doc 13):** un bloqueo por piratería **no cancela** los derechos de borrar la voz ni la contranotificación; una denuncia de voz **no** es piratería. Los datos del usuario **siguen accesibles** tras una revocación (doc 19 RE-20).

## 8. Aceptación y registro

**[C1, contrato provisional]** Seis casillas de aceptación (la de ejecución inmediata solo donde la ley lo permita) y privacidad informativa; los textos mostrados incluyen importe final, impuestos, descriptor y fecha de renovación parametrizados por `oferta_id` (**sin ejemplos con divisa ni fechas fijas**); el hash del texto mostrado se guarda en `aceptaciones.ctx`.

### 8.1 Premium con cuenta (antes del pago)
Casillas **separadas** (ninguna premarcada), cada una con su versión y huella (doc 05 §3.20-3.21). `canal` = `web` (DD-13: la app no muestra formularios de pago; `app_local` solo queda para la aceptación del primer arranque por `install_id`); **sin IP**; fecha **UTC** del servidor.

| # | `documento_codigo` | Modo | Casilla |
|---|---|---|---|
| 1 | `terminos` | aceptación | Términos y Condiciones |
| 2 | `contrato_licencia` | aceptación | Contrato y licencia de uso |
| 3 | `uso_aceptable` | aceptación | Política de uso aceptable |
| 4 | **`reembolsos_bajas` (nuevo)** | aceptación | Política de reembolsos y bajas |
| 5 | `privacidad` | informativo (lectura) | Aviso de privacidad |
| 6 | **`renovacion_automatica` (nuevo)** | aceptación | Autorización de cobro recurrente con precio y periodicidad |
| 7 | **`ejecucion_inmediata` (nuevo)** | aceptación | Inicio inmediato y renuncia al retracto **donde la ley lo permita** |

### 8.2 Plan gratis anónimo (primer arranque)
Casillas 1 a 3 y 5 (y la de mayoría de edad `mayoria_edad`), registradas contra `install_id` (sujeto `install`, hash de cadena por sujeto). Al crear cuenta o suscribirse se **vuelve a aceptar** (la aceptación de la instalación no sustituye la del pago).

### 8.3 Textos (español)

Los textos se muestran **en el sitio web** (DD-13): la app no los muestra ni procesa pagos.

**Casilla 4 (reembolsos y bajas):** "He leído y acepto la **Política de reembolsos, cancelación y bajas** (versión {version}). Entiendo que tengo una garantía de 7 días en mi primer cobro, que puedo cancelar en cualquier momento y que, después de esa ventana, no hay reembolso por insatisfacción, salvo lo que la ley me reconozca."

**Casilla 6 (renovación automática, justo encima del botón de pago):** "Autorizo a Ferimenty a cobrar **USD {monto} {cada mes|cada año}** a mi método de pago, **empezando hoy**, y a **renovar automáticamente** cada {mes|año} al mismo precio hasta que yo cancele. Me avisarán por correo **{7|30} días antes** de cada cobro. Puedo cancelar en un clic desde Cuenta > Suscripción; conservaré Premium hasta el final del período pagado."

**Casilla 7 (ejecución inmediata):** "Quiero **usar Premium de inmediato**. Entiendo que, **en los países donde la ley lo permite**, usar el servicio puede hacerme perder el derecho de desistimiento; esto **no afecta** mis derechos que no se puedan renunciar ni la garantía de 7 días."

**Casilla 1-3 (resumen para la pantalla):** "Acepto los Términos y Condiciones, el Contrato y licencia de uso y la Política de uso aceptable (versión {version})." (Cada una con su casilla si el abogado lo exige.)

**Aviso antes del cobro (pantalla de pago):** "Vas a pagar **USD {monto}** hoy por **Ferimenty Premium {mensual|anual}**. Se renueva automáticamente el **{fecha}** y cada {mes|año} por **USD {monto}** hasta que canceles. Cancela cuando quieras en un clic. Garantía de 7 días en tu primer cobro. El cargo aparecerá como **{descriptor}**."

**Correo de renovación (mensual, 7 días antes):** "Asunto: Tu Ferimenty Premium se renueva el {fecha} por USD {monto}. Hola {usuario}: el {fecha} cobraremos **USD {monto}** a tu {método} por tu plan mensual. Si no quieres renovar, **cancela antes del {fecha}** en Cuenta > Suscripción y no se te cobrará; conservarás Premium hasta {fecha_fin}. Más información: {política}. Si no reconoces este mensaje, escríbenos."

**Correo de renovación anual (30 días antes):** igual, con "Tu plan **anual** se renueva el {fecha} por **USD {monto}**; si no te interesa, cancela antes. Si ya renovaste y no usaste Premium, tienes 7 días para pedir el reembolso."

### 8.4 Textos (inglés)

**Box 4:** "I have read and accept the **Refund, Cancellation and Termination Policy** (version {version}). I understand that I have a 7-day guarantee on my first charge, that I can cancel at any time, and that after that window there is no refund for dissatisfaction, except where the law gives me a right to one."

**Box 6:** "I authorize Ferimenty to charge **USD {amount} {every month|every year}** to my payment method, **starting today**, and to **renew automatically** every {month|year} at the same price until I cancel. I will receive an email **{7|30} days before** each charge. I can cancel in one click under Account > Subscription and keep Premium until the end of the paid period."

**Box 7:** "I want to **use Premium immediately**. I understand that, **in countries where the law allows it**, using the service may make me lose my right of withdrawal. This **does not affect** any rights I cannot waive or the 7-day guarantee."

**Pre-charge notice:** "You will pay **USD {amount}** today for **Ferimenty Premium {monthly|annual}**. It renews automatically on **{date}** and every {month|year} for **USD {amount}** until you cancel. Cancel anytime in one click. 7-day guarantee on your first charge. The charge will appear as **{descriptor}**."

**Renewal email (monthly, 7 days before):** "Subject: Your Ferimenty Premium renews on {date} for USD {amount}. Hi {username}: on {date} we will charge **USD {amount}** to your {method} for your monthly plan. If you do not want to renew, **cancel before {date}** under Account > Subscription and you will not be charged; you keep Premium until {end_date}. More details: {policy}. If you do not recognize this message, contact us."

**Renewal email (annual, 30 days before):** same, with "Your **annual** plan renews on {date} for **USD {amount}**; cancel before then if you do not want it. If you already renewed and did not use Premium, you have 7 days to request a refund."

### 8.5 Reglas del registro
Cada texto exacto vive en `documentos_legales` (versión inmutable). Aceptación = **una fila por documento** (doc 05 §3.21). El correo de aviso se registra como `aviso_enviado` (identificador del mensaje, no la dirección). **Retención** de aceptaciones: vida de la cuenta + 5 años tras el cierre (doc 05 §3.21 y 16 [J]); California exige conservar la prueba de consentimiento **≥ 3 años o 1 año tras terminar** [SECUNDARIO]. Para el sujeto `install` sin cuenta: política de borrado al desinstalar o tras **[POR COMPLETAR]** de inactividad.

## 9. Riesgos y qué debe revisar un abogado [J]

| # | Riesgo | Nivel | Mitigación |
|---|---|---|---|
| R1 | Cláusula de "sin reembolso" ineficaz en México, Argentina, Brasil y UE | Alto | Ventana de 7 días y mínimos locales; no basar nada en renuncias |
| R2 | Incumplir el aviso de renovación o la cancelación inmediata (México, multas hasta 3 M de pesos [SECUNDARIO]) | Alto | Aviso 7/30 días; botón en la cuenta; registro del envío |
| R3 | Disputas con tasa de 1.6 % o más | Medio | Garantía de 7 días, descriptor claro, avisos y evidencia |
| R4 | Baja por piratería sin debido proceso (decisión automatizada, bloqueos injustos) | Medio | Dos señales, revisión humana, apelación |
| R5 | Retener dinero tras la baja (cláusula abusiva) | Medio | Solo en fraude demostrado |
| R6 | Retención de datos antifraude sin base clara ni consentimiento | Medio | Interés legítimo, mínimo, 24 meses, declarado |
| R7 | Lease de 35 días amplía la ventana de uso tras una baja | Medio | Ticket en línea, revocación al reembolso, lease corto con banderas |
| R8 | Diferencias PayPal (cobertura al vendedor, comisiones) | Medio | Stripe como principal; PayPal solo con la misma política |
| R9 | Precios de 1.99 con comisión del 19 %: cada reembolso quita margen | Bajo | Anual como oferta principal |
| R10 | Países no verificados (Perú, Chile, Colombia) | Medio | Garantía común y revisión por país |
| R11 | El UK regime (DMCCA) cambia fechas | Bajo | Diseño compatible; vigilar |

**Para el abogado:** (1) eficacia de la renuncia de 5.6 por país; (2) aplicabilidad de la C-234/25 al producto y la necesidad del botón de desistimiento en la UE; (3) texto exacto del art. 56 de la LFPC sobre servicios y la fracción VIII; (4) texto de California (B&P 17600-17606) y ROSCA; (5) cláusula de no reembolso por piratería y la apelación; (6) base y plazo de retención de antifraude (RGPD y la ley mexicana de datos); (7) impuestos y facturación (IVA, CFDI); (8) retención de evidencia de aceptación; (9) si el menor debe recibir reembolso total.

## 10. Cambios requeridos en otros documentos (no se editan aquí)

| Documento | Cambio requerido |
|---|---|
| **Estado (2026-11-20):** aplicado a los borradores de términos, contrato, uso aceptable y privacidad (con `[POR COMPLETAR]` y sin cifras legales nuevas), al doc 05 §3.20-3.21 y al doc 18 (§5.4, §10.6, §10.9, §12-§16) y al 19 (LIC-13, LIC-15, LIC-17). **Pendiente:** 05 §10, 06 PRX-05, 09 §14 y 13. | **[C1, contrato provisional]** **Argentina (pendiente de revisión legal):** corregir la referencia derogada (Disposición 954/2025 y 3/2026) y revisar el precedente europeo señalado en doc 20 H-15. |
| **Términos** (`legal/terminos-y-condiciones.md`) | §2 listar la nueva política en el Acuerdo; §4: premium con cuenta, plan gratis anónimo e `install_id`; **nueva sección "Suscripciones"**: precio, renovación, cancelación, cambio de precio y remisión a la política; §12: cierre y suspensión por piratería con la escala y apelación (hoy habla de "abuso" en general); §13.1/13.3: **ajustar la limitación de responsabilidad al reembolso mínimo legal**; §14.4: resolver el `[POR COMPLETAR: reembolso proporcional]` con la regla de 7 días y la prorrata; §14.6: aplicar a los avisos de renovación |
| **Contrato y licencia** (`legal/contrato-de-usuario-licencia-de-uso.md`) | §2: ampliar prohibiciones (parchear el binario o la licencia, forjar tickets, redistribuir activos protegidos, compartir licencias, abuso del MCP) y **enlazar con la escala de baja**; licencia **revocable** con **lease** y lista de revocación; qué pasa con los proyectos tras la baja (siguen disponibles); dispositivos permitidos (2/3); referidos y su cancelación |
| **Uso aceptable** (`legal/politica-de-uso-aceptable.md`) | §2.6: añadir las conductas del §10.1 del borrador (parcheo, reventa, referidos falsos, evasión por MCP); §4: remitir a la escala de licencia y a la apelación; aclarar que el fraude de licencia se resuelve en la política de reembolsos |
| **Privacidad** (`legal/politica-de-privacidad.md`) | Añadir: **`install_id`** como dato seudónimo del plan gratis; **datos de pago** (Stripe/PayPal: huella de tarjeta, descriptor, país de facturación) y su encargado; **telemetría de manipulación** RE-17 (interés legítimo, sin IP); **lista antifraude** (HMAC de correo, `install_id` y huella; 24 meses; base y fin); **registro de aceptaciones por `install_id`**; conservación de comprobantes de pago y reembolso (fiscal); decisiones automatizadas y revisión humana; resolver la contradicción del **hash de IP** (doc 18 §10.1) frente a "no guardamos IP" |
| **Doc 18** | §10.6: **reembolsada = revocar licencia** y ventana de 7 días; §3.2: mensaje "Cancela cuando quieras" + garantía; S14/Q8: marcar como **resueltas por este análisis**; §9.3/9.7: **lease premium** (35 días, ya en 18 §9.7bis); `install_id` y plan gratis anónimo (no existen en el doc); R13/estado disputado: Premium suspendido, no baja; §5.4: añadir `bajas` (motivo, nivel, fecha, apelación, retención) y la lista antifraude hasheada; correo de renovación en §10; LIC-15 y QP-04 con la escala; X4 en §12.2: entregables de este doc; **Stripe Tax/IVA** y recordatorios (7 días mensual, 30 anual) |
| **Doc 05** | `documentos_legales.codigo`: añadir `reembolsos_bajas`, `renovacion_automatica`, `ejecucion_inmediata` (y `obligatorio_en` = `pago`); `aceptaciones`: **sujeto `install`** (hoy solo `usuario_id`) y acción `pago`; retención del sujeto anónimo |
| **Doc 09 / 13** | 09 §14: actualizar con la política de reembolsos y el desistimiento; 13: indicar el **reembolso a menores** y la prioridad de menores sobre la escala de piratería |
| **Doc 18 (DD-12, DD-13)** | Hecho (2026-11-20): premium sin topes; cuenta y pago solo en la web (reembolso, cancelación y aceptaciones en el sitio); `canal` `web` en las aceptaciones de pago; ejecución en 18 §10.9 y §10.10 |
| **README** | Filas añadidas y actualizadas (hecho) |

## 11. Lo no verificado y lo que falta

- **No verificado:** páginas oficiales de Adobe (403), PayPal (acuerdo de usuario, 403), Planalto (CDC, bloqueado) y SERNAC/BCN (conexión rechazada); texto íntegro del **art. 56 LFPC** y su aplicación a servicios digitales; multas de la reforma (solo prensa); excepciones de **Chile y Colombia** sobre servicios iniciados; **Perú**; fechas del régimen del **Reino Unido**; aplicación nacional del **botón de desistimiento de la UE**; texto exacto de la **ley de California** (fuentes discrepan en plazos del aviso); la jurisprudencia del STJ citada por blogs; comisiones de PayPal.
- **Estimaciones propias:** porcentajes de descontentos, solicitudes y disputas (§5.3); el 7 % de penalización de costo; los tiempos del proceso (7, 14, 30 días y 10 días hábiles) y los umbrales de falla (48 h, 3 veces).
- **Fuera de alcance:** impuestos y facturación (en el [doc 21](21-pagos-latam-usa-y-fiscal.md), no asesoría fiscal), el doc 20 (revisión de Codex, pendiente) y la implementación.

## 12. Fuentes (leídas 2026-11-19 y 2026-11-20)

Oficiales: DOF 12-dic-2025 (nota 5775999); gob.mx/profeco (comunicados de 2026-03-17 y 2026-09-20); EUR-Lex 2011/83 y C-234/25; infoleg Res. 424/2020; docs.stripe.com (refunds, disputes, monitoring-programs, billing/revenue-recovery/customer-emails); spotify.com/legal/end-user-agreement (2026-09-04); sales.jetbrains.com; notion.com/pricing; figma.com/legal/renewal-and-cancellation. Secundarias: Jones Day (2026-05), Kirkland (2025-07), Gibson Dunn (2026-02), Cooley y Sheppard Mullin (California), Taylor Wessing y Wiggin (Reino Unido), William Fry y Lexology (botón de desistimiento), Chargeflow y blogs de disputas, SERNAC/SUSESO/Conadecus, Migalhas, Jusbrasil, blogs de Perú y de indies de macOS, y reportes sobre Adobe.
