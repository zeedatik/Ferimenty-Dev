# 21 - Pagos para LATAM y EE. UU., base fiscal y firma de código

> Solo investigación y planeación (2026-11-19). **No es asesoría fiscal ni legal**: lo fiscal se marca para llevarlo a un contador (§2.5). No se supone la situación fiscal del dueño; se exponen opciones. Etiquetas: **[VERIFICADO fuente, fecha]** = leído en la fuente indicada; **[ESTIMACIÓN]** = cálculo o inferencia propia o dato de fuente secundaria sin confirmar. Las páginas se leyeron con extractor automático y buscador: reconfirmar en la página oficial antes de contratar.
>
> Complementa el [doc 18](18-plan-suscripcion-referidos-y-proteccion.md) §5-§6 y §9.12 (Q1, Q13, Q14) y el [doc 10](10-almacenamiento-costos-y-proveedores.md). Los 12 cambios de §6 se integraron en el doc 18 el 2026-11-20. **Firma, DD-14 (2026-11-20): NO HABRÁ FIRMA DE CÓDIGO (ni Apple Developer ni certificados de Windows); el escenario base de costos y equilibrio es SIN firma, y los escenarios con firma (§4, §5) son solo referencia opcional futura; guía para el usuario: [guía de instalación](guia-instalacion-sin-firma.md).** Historial, contradicción resuelta en dos pasos: DD-9 (2026-11-20) exigió firmar antes del primer cobro y **DD-13 (2026-11-20) la enmienda: la cuenta y el cobro ocurren solo en la web (la app no procesa pagos), así que la firma es recomendación y el dueño decide cuándo (§0.5, §4.4; doc 18, «Firma: decisión pendiente», Q28)**. **Sitio web para Stripe:** DD-13 convierte el sitio oficial en parte del producto y Stripe puede revisarlo: §2.7.

> **DD-16 (2026-11-21): PayPal pasa de «a solicitar» a SEGUNDO MÉTODO DE PAGO decidido** (además de Stripe), y los pagos de PayPal deben llegar a la cuenta de PayPal Business del dueño. Un enlace público tipo PayPal.me o un botón de pago único **no sirve** para la suscripción (no es recurrente y no permite saber qué cuenta o instalación pagó): se integra **PayPal Subscriptions** por API REST (§1.5). La **tarifa de micropagos sigue sin estar verificada para México** y es solo un posible ahorro: PayPal funciona con la tarifa estándar si no la aprueban.

## 0. Resumen y decisiones recomendadas

1. **La disyuntiva «abrir entidad fiscal + Stripe» o «solo PayPal» está mal planteada**: cobrar por internet genera ingresos que hay que declarar en México con cualquiera de las dos vías; lo que cambia es el trámite de alta. Para Stripe México basta una **persona física con actividad empresarial (RFC)**, no una persona moral [VERIFICADO support.stripe.com/questions/required-information-to-open-your-stripe-account-in-mexico, 2026-11-19]. Si el dueño aún no tiene ese alta, es el primer paso para ambas pasarelas (PayPal Business también pide identificar al titular; el requisito exacto de RFC en PayPal México no se pudo verificar).
2. **Hallazgo clave: la tarifa de micropagos de PayPal existe y a USD 1.99 sale más barata que Stripe** (~13 % frente a ~18 % con tarjeta de EE. UU., §1.3). Pero hay que solicitarla, PayPal la aprueba caso por caso, y se aplica a **todos** los cobros comerciales de la cuenta [VERIFICADO paypalobjects.com/marketing/ua/OA/merchant-fees/es-MX-052826.pdf, actualizado 2026-05-28]. PayPal no sustituye a Stripe: en LATAM menos gente paga con saldo PayPal, y su régimen de retenciones y disputas es más severo [ESTIMACIÓN].
3. **Fase 1 recomendada (DD-16)**: Stripe México (tarjetas) como método principal + **PayPal Subscriptions como segundo método decidido** (se construye con sandbox desde ya y se abre al cobro con la cuenta Business verificada); **solicitar los micropagos** en paralelo (ahorro posible, no condición). Precios: USD 1.99/mes y USD 14.99/año globales; MXN 35/mes y MXN 269/año para tarjetas mexicanas (cobro en MXN, sin conversión). El plan anual se destaca como ancla pero no se oculta el mensual.
4. **Impuestos**: no hay manera barata de cumplir el IVA digital de cada país de LATAM con un producto de USD 2. Opciones y riesgos en §2.6; recomendación: abrir en Fase 1 solo México y EE. UU. (más LATAM tras la revisión del contador) y evaluar **Stripe Managed Payments** (MoR de Stripe, +3.5 %) como alternativa al MoR clásico de 30 %.
5. **Firma [DD-14: no habrá firma de código; este punto queda como referencia opcional futura]**. Historial: recomendación de este análisis; DD-9 la había vuelto requisito previo al cobro y DD-13 la dejó como recomendación; **DD-14 (2026-11-20) la elimina por costo («no quiero gastar tanto»)**. Referencia, solo si algún día se firmara: Apple Developer Program (USD 99/año) para Mac. En Windows **Azure Artifact Signing no está disponible para una persona física en México** [VERIFICADO learn.microsoft.com code-signing-options, actualizado 2026-11-10]; la ruta más barata sería **Microsoft Store (MSIX), que firma gratis**, o un certificado OV (~USD 100-300/año).
6. **Punto de equilibrio (escenario base DD-14, sin firma ni Apple):** **6 pagantes** sin contador y **29** con contador de pago (~USD 30/mes, supuesto) (§5). Referencia opcional futura con firma: **12** (Mac firmado + Windows por Store), **19** (con certificado OV) y **42** (OV + contador).

## 1. Comparativa de pasarelas (cobros recurrentes de ~USD 2)

**[C1, contrato provisional]** El contrato modela un `ProveedorPago` con **capacidades verificables** (`micropagos`, `recurrencia`, `reembolso`, `divisa`) y `metodos_pago_habilitados = [card]` al inicio (H-16). OXXO queda fuera (sin recurrencia ni reembolso nativo; MCC 6538). DD-16 incorpora **PayPal Subscriptions** como segundo método. El adaptador se puede desarrollar con un proveedor simulado y probar en sandbox con credenciales de prueba. El webhook permanece deshabilitado para producción hasta superar los casos de aceptación y verificar la cuenta Business, las credenciales y el webhook live. La aprobación de micropagos es opcional. Managed Payments (MoR) y el MCC de OXXO quedan por verificar con el proveedor.

### 1.1 Datos de cada opción

| Opción | Tarifa (cuenta del dueño en México) | Recurrente | Notas y límites |
|---|---|---|---|
| **Stripe México** | Nacional 3.6 % + MXN 3.00; +0.5 % tarjeta internacional; +2 % conversión; **Billing 0.7 %**; disputa MXN 150; cobro mínimo MXN 10 [VERIFICADO stripe.com/mx/pricing y docs.stripe.com/currencies, 2026-11-19, vía doc 18 §6.1] | Sí (Billing; **Checkout alojado y Customer Portal** desde el sitio web, DD-13) | Liquida en MXN a una CLABE. IVA 16 % sobre comisiones: probable, **no verificado** [ESTIMACIÓN]. |
| Stripe: OXXO | 4 % + MXN 3.00 (secundaria) | **No** | OXXO «no es un método recurrente»; solo pagos únicos, MXN 10 a 10 000; excluye negocios de «suscripción de marketing directo» [VERIFICADO docs.stripe.com/payments/oxxo vía búsqueda, 2026-11-19]. Útil solo para vender el **plan anual por única vez** (no renueva solo). |
| Stripe: SPEI, MSI | SPEI 4 % + MXN 3.00 (secundaria); MSI hasta 24 meses con tarjetas de crédito mexicanas | SPEI/MSI en suscripción: **no verificado** | No hay documento oficial leído que permita SPEI o MSI en Billing; tratarlos como pago único del anual hasta confirmar con Stripe. |
| **PayPal (México)** | Estándar nacional: **3.95 % + MXN 4.00** (página oficial MX vía búsqueda); el PDF oficial es-MX del 2026-05-28 (mercados «todos los demás») muestra 3.40 % nacional y **4.40 % + fija internacional** (USD 0.30 / MXN 4.00). **Contradicción: confirmar en la cuenta.** Conversión de divisa: 3.0-4.5 % según tabla (MXN: 4.00 % [ESTIMACIÓN]) | Sí (Suscripciones, sin cargo mensual adicional en la página de EE. UU.: 0 USD mensual) | Disputa: MXN 110 / USD 10 (tabla «otros mercados», **no** confirmada para MX); máximo según tipo. Retención de fondos/reservas: **no verificado**; es un riesgo conocido en cuentas nuevas de bienes digitales [ESTIMACIÓN]. |
| **PayPal micropagos** | **5.00 % + MXN 0.55 / USD 0.05 nacional; internacional 5.50 % + USD 0.05 (bienes digitales) o 6.00 %** [VERIFICADO PDF es-MX 2026-05-28]. En EE. UU. la página oficial muestra 4.99 % + USD 0.09 | Sí | **Se solicita** («contáctenos», sujeta a aprobación previa; criterios: volumen, ticket promedio y cuenta al corriente). Una vez aprobada **se aplica a todos los pagos comerciales** de la cuenta; su ventaja se pierde sobre ~USD 10-12 de ticket promedio [VERIFICADO paypal.com fees / guías secundarias, 2026-11-19]. |
| **Mercado Pago (MX)** | Suscripciones: 3.19 % + IVA (cobro inmediato) o 2.89 % + IVA (a 10 días) [lectura secundaria de la página oficial, 2026-10-09; **no verificado**]. Checkout general: 3.49 % + MXN 4 [secundaria] | Sí (Suscripciones) | Las cuentas son **por país**; no hay cuenta regional. Cobrar en Argentina/Brasil/Chile/Colombia exigiría cuentas y alta fiscal local en cada uno [secundaria]. **Descartado como pasarela LATAM**; solo sirve para tarjetas/saldo mexicanos. |
| **Paddle (MoR)** | 5 % + USD 0.50; «bajo USD 10: contactar para precio a medida» [VERIFICADO paddle.com/pricing, 2026-11-19] | Sí | Gestiona impuestos globales. Pagos: comisión de conversión/cuota SWIFT sin confirmar. Cobertura de pago a México: no confirmada. |
| **Polar (MoR)** | Starter 5 % + USD 0.50; +1.5 % tarjetas no estadounidenses; USD 2/mes por retiros activos más 0.25 % + USD 0.25 por retiro y conversión de 0.25 %-1 %; México figura entre los países de retiro [VERIFICADO polar.sh/docs/merchant-of-record/fees y /supported-countries, 2026-11-19] | Sí | El 4 % + 40¢ que aparece en blogs es la tarifa «Early Member», solo para organizaciones creadas antes del 2026-05-27. |
| **Stripe Managed Payments (MoR de Stripe)** | **+3.5 %** sobre las comisiones estándar de Stripe; impuestos indirectos en 75+ países [VERIFICADO stripe.com/managed-payments y stripe.com/pricing vía búsqueda, 2026-11-19] | Sí | **No verificado** que una cuenta mexicana sea elegible ni qué países cubre. No incluye PayPal. Es el destino que Stripe ofrece a Lemon Squeezy. |
| Lemon Squeezy | 5 % + USD 0.50 | — | **Cerrado**: no admite altas desde 2026-11-16 y deja de procesar el **2027-03-31** [secundarias coherentes entre sí + lemonsqueezy.com, 2026-11-19]. Descartado. |
| **Mac App Store / Microsoft Store** | Apple: 30 %, o **15 %** con el Small Business Program (ingresos < USD 1 M) y 15 % tras el año de suscripción [secundarias, **no verificado en Apple**]. Microsoft: **15 % en apps** con su plataforma de cobro, y las apps que no son juegos **pueden usar su propio cobro y conservar el 100 %** [VERIFICADO learn.microsoft.com/windows/apps/publish, 2026-11-19]. Registro de desarrollador individual gratis desde 2025 [secundarias] | Sí (IAP) | Apple exige IAP para vender contenido digital en la tienda y sandbox para el Mac App Store; una app que lanza ffmpeg, Chromium y Ollama difícilmente pasa el sandbox [ESTIMACIÓN]. Microsoft Store con cobro propio es viable (§4.3). |

### 1.2 Fórmulas y supuestos del neto

Neto = precio − comisión. Tipo de cambio **18 MXN/USD** [ESTIMACIÓN]; **IVA 16 % sobre todas las comisiones** de Stripe y PayPal (supuesto prudente; en la conversión de PayPal no se aplica IVA). Mezcla de tarjetas del ejemplo: 25 % México, 50 % EE. UU., 25 % otros países LATAM.

- **Stripe México**: `comisión = (p × (3.6 % + 0.7 % + 0.5 % si tarjeta internacional + 2 % si hay conversión) + MXN 3 / 18) × 1.16`. Tarjeta mexicana cobrada en MXN: sin +0.5 % ni +2 %. Tarjeta de EE. UU. o LATAM cobrada en USD: +0.5 % y +2 % (la cuenta liquida en MXN).
- **PayPal estándar**: nacional `(p × 3.95 % + MXN 4/18) × 1.16`; internacional `(p × 4.40 % + USD 0.30) × 1.16`; si se convierte USD→MXN se resta además 4 % de p.
- **PayPal micropagos**: nacional `(p × 5.0 % + MXN 0.55/18) × 1.16`; internacional `(p × 5.5 % + USD 0.05) × 1.16`; conversión 4 % si aplica.
- **Mercado Pago**: `p × 3.19 % × 1.16` (sin tarifa fija; dato secundario).
- **MoR (Paddle/Polar)**: `p × 5 % + USD 0.50` (+1.5 % en Polar con tarjeta no estadounidense). El impuesto lo añade el MoR al precio y no sale de estas cifras.
- **Tiendas**: `p × 15 %`.

### 1.3 Neto por cobro (USD)

| Opción | USD 1.99: tarjeta MX | USD 1.99: tarjeta EE. UU. | USD 1.99: otro país LATAM | USD 14.99: tarjeta MX | USD 14.99: tarjeta EE. UU. | USD 14.99: otro país LATAM |
|---|---|---|---|---|---|---|
| Stripe México | 1.70 (14.7 %) | 1.64 (17.6 %) | 1.64 (17.6 %) | 14.05 (6.3 %) | 13.61 (9.2 %) | 13.61 (9.2 %) |
| PayPal estándar (con conversión 4 %) | 1.64 (17.5 %) | 1.46 (26.6 %) | 1.46 (26.6 %) | 14.05 (6.3 %) | 13.28 (11.4 %) | 13.28 (11.4 %) |
| PayPal estándar (sin conversión: saldo en USD) | — | 1.54 (22.6 %) | 1.54 (22.6 %) | — | 13.88 (7.4 %) | 13.88 (7.4 %) |
| **PayPal micropagos** (con conversión 4 %) | **1.84 (7.6 %)** | **1.73 (13.3 %)** | **1.73 (13.3 %)** | 14.09 (6.0 %) | 13.38 (10.8 %) | 13.38 (10.8 %) |
| PayPal micropagos (sin conversión) | — | 1.81 (9.3 %) | 1.81 (9.3 %) | — | 13.98 (6.8 %) | 13.98 (6.8 %) |
| Mercado Pago (solo MX; no verificado) | 1.92 (3.7 %) | n/d | n/d | 14.44 (3.7 %) | n/d | n/d |
| Paddle (MoR) | 1.39 (30.1 %) | 1.39 | 1.39 | 13.74 (8.3 %) | 13.74 | 13.74 |
| Polar Starter | 1.39 | 1.39 | 1.36 (31.6 %) | 13.74 | 13.74 | 13.52 (9.8 %) |
| Stripe + Managed Payments (+3.5 %) [ESTIMACIÓN] | 1.60 | 1.56 (21.7 %) | 1.56 | ~13.5 | ~13.1 | ~13.1 |
| Tienda (15 %) | 1.69 | 1.69 | 1.69 | 12.74 | 12.74 | 12.74 |

Lectura: (a) con USD 1.99 el orden es micropagos de PayPal > Stripe > tienda > MoR clásico; (b) con USD 14.99 Stripe, PayPal y MoR quedan en 6-11 % y la tarifa fija deja de importar; (c) el MoR clásico solo se justifica por el impuesto, no por el costo; (d) el neto de las tiendas incluye impuestos y distribución gestionados por Apple/Microsoft, pero cuesta 15 % siempre. **Estas cifras no incluyen impuestos de venta/IVA ni el ISR del dueño.**

### 1.4 Disputas y contracargos

| Pasarela | Costo por disputa | Equivale a... | Observaciones |
|---|---|---|---|
| Stripe México | MXN 150 (~USD 8.33) + se pierde el importe | 4.2 cobros de USD 1.99 | [VERIFICADO stripe.com/mx/pricing, 2026-11-19]. Responder la disputa no tiene cargo extra reportado en MX. |
| PayPal | MXN 110 / USD 10 (tabla de «otros mercados»; la cuenta puede mostrar otra) + el importe | 5 cobros de USD 1.99 | Las disputas de comprador a vendedor las inicia el comprador sin tarjeta («reclamación»); PayPal puede retener fondos durante la disputa [ESTIMACIÓN]. |
| MoR | A cargo del MoR (Polar cobra USD 15 por disputa en su plan de pago) | — | Reduce el riesgo del dueño. |

Un producto de USD 2 con tasa de disputa de 0.3 % cuesta ~0.025 USD por cobro; **lo peligroso es la tasa**: Stripe y las redes pueden restringir la cuenta con tasas sostenidas cercanas al 1 % (umbral exacto: no verificado). Mitigaciones: descriptor claro en el estado de cuenta, correo de recibo, cancelación en un clic, reembolso fácil (ver doc 18 §10.6).

### 1.5 PayPal como segundo método decidido (DD-16, 2026-11-21)

**Qué se integra.** PayPal Subscriptions: Catalog Products, Billing Plans y Subscriptions por API REST con las credenciales de una cuenta **Business**, aprobación del usuario en PayPal y webhooks verificados. **No sirve** un enlace PayPal.me ni un botón de pago único. Flujo y contrato: [doc 18 DD-16](18-plan-suscripcion-referidos-y-proteccion.md), [`CLOUD-C1.md` H-20](contratos/CLOUD-C1.md).

**Vigencia de las cifras (2026-11-21).** La tabla y los importes de esta sección conservan los supuestos históricos de §1.3. La edición del 13 de octubre de 2026 para comercios en México distingue la comisión estándar nacional y el recargo internacional, los micropagos digitales sujetos a aprobación y la conversión de pagos recibidos. También indica que PayPal conserva la comisión original al reembolsar una transacción comercial. Queda por comprobar planes, monedas y flujo de pago en sandbox y confirmar las condiciones efectivas de Subscriptions en la cuenta Business del titular antes de habilitar el cobro. [Tarifas oficiales de PayPal México](https://www.paypal.com/mx/business/paypal-business-fees).

**Neto por cobro** (de §1.3, mismo método de cálculo; IVA 16 % sobre comisiones y conversión 4 %: [ESTIMACIÓN]):

| Escenario | USD 1.99 tarjeta o saldo MX | USD 1.99 EE. UU. o LATAM | USD 14.99 MX | USD 14.99 EE. UU. o LATAM | Estado |
|---|---|---|---|---|---|
| **Con micropagos aprobados** | 1.84 | 1.73 (peor caso, internacional al 6.00 %: 1.71) | 14.09 | 13.38 | Tarifa del PDF es-MX 2026-05-28 [VERIFICADO paypalobjects.com, 2026-11-19]; **aprobación y aplicación a México: NO VERIFICADO** |
| **Sin micropagos (estándar)** | 1.64 | 1.46 | 14.05 | 13.28 | Tarifa estándar de México en disputa entre fuentes (3.95 % + MXN 4.00 frente a 3.40 %/4.40 %): **NO VERIFICADO**, confirmar en la cuenta |

Regla de planeación: **usar el neto sin micropagos (1.64 / 1.46) como base del plan** y tratar los micropagos como mejora si se aprueban. Conversión de divisa: 4.0 % es supuesto; una hoja oficial de tarifas a consumidores de México (julio 2024) indica **3.50 % sobre el tipo base más IVA** [SECUNDARIO, indirecto, lectura vía buscador 2026-11-20]; confirmar en la cuenta.

**Micropagos: condición y cómo se solicita** [VERIFICADO paypal.com/us/cshelp (HELP549) y páginas de tarifas, lectura vía buscador 2026-11-20]: es una tarifa para negocios que cobran **menos de USD 10** (o su equivalente local) por pago; se solicita a PayPal (contacto o chat, «Set up PayPal Micropayments»), con **aprobación previa**; si se aprueba, la tarifa estática se aplica a **todos** los pagos comerciales de la cuenta. La estructura genérica es 5.00 % + tarifa fija nacional y 6.00 % + tarifa fija internacional; la fija y la tarifa de México salen del PDF es-MX. [SECUNDARIO] la aprobación tarda unos días hábiles.

**Condiciones y riesgos de la cuenta** (todo [NO VERIFICADO] oficialmente salvo lo indicado):
- Cuenta **Business**, a nombre del titular, residente en México y mayor de 18 años [VERIFICADO paypal.com/mx/legalhub/paypal/useragreement-full, lectura vía buscador 2026-11-20]; CLABE vinculada y verificación bancaria (2-5 días hábiles según blogs) [SECUNDARIO]; si se exige RFC o CURP, confirmar con PayPal.
- **Disponibilidad de Subscriptions y Billing Plans para vendedores mexicanos y monedas USD y MXN: NO VERIFICADO** en la documentación oficial; una lista de un socio (WHMCS) incluye México para pagos recurrentes con PayPal [SECUNDARIO]. Se comprueba creando un plan en sandbox y en live antes de abrir el cobro.
- **Retención de fondos**: reportada hasta 21 días en cuentas nuevas o con disputas, y reservas móviles en bienes digitales [SECUNDARIO]. Efecto: flujo de caja, no el neto; planear que el primer mes no esté disponible.
- **Protección del vendedor**: PayPal excluye la mayoría de los bienes digitales [SECUNDARIO]: asumir que las disputas se pierden salvo evidencia sólida.
- **Disputas**: cargo por disputa en México no verificado (MXN 110 / USD 10 en la tabla de «otros mercados» frente a USD 20 en una fuente secundaria para pagos con tarjeta fuera de cuenta PayPal); una tasa alta puede limitar la cuenta [PREVIO].
- **Reembolsos**: dentro de 180 días por API; si PayPal devuelve parte de su comisión no está verificado para México [SECUNDARIO: sí la devolvería parcialmente]; el plan usa **comisión retenida** como peor caso.
- **Privacidad**: PayPal devuelve correo, nombre y dirección del pagador; Ferimenty guarda solo IDs y una huella HMAC del pagador (doc 18 §10.8).

**Acciones previas del dueño (PayPal)**: (1) cuenta Business verificada y cuenta bancaria; (2) solicitar micropagos; (3) crear una app REST en el panel de desarrollador y entregar credenciales sandbox (y live al abrir el cobro); (4) crear cuentas de prueba; (5) configurar los webhooks hacia `https://ferimenty.com/v1/webhooks/paypal` y guardar los `webhook_id`; (6) confirmar con el contador el tratamiento de los depósitos de PayPal (§2.5, pregunta 4).

## 2. ¿Qué necesita el dueño en México para constituir la cuenta?

### 2.1 Opciones de alta (a decidir con contador)

| Opción | Qué es | Pros | Contras / dudas |
|---|---|---|---|
| **A. Persona física con actividad empresarial (RESICO)** | Régimen Simplificado de Confianza. Según blogs contables 2026: límite de ingresos **3.5 millones de MXN/año**, ISR de **1 % a 2.5 %** sobre lo cobrado, sin deducciones, declaraciones mensuales (día 17), CFDI de todo ingreso, e.firma vigente [blogs: alegra, carbajalcontadores, 2026; **no oficial: verificar LISR art. 113-E y RMF 2026**] | Trámite ligero; Stripe MX lo acepta como «Sole Proprietorship»; tasa baja con ingresos pequeños | Si hay otras actividades, topes combinados; el dueño responde con patrimonio personal; IVA se declara aparte (mensual) |
| B. Persona física con actividad empresarial (régimen general) | Con deducciones | Permite deducir gastos (VPS, firma, contador) | Tasas progresivas y más obligaciones |
| C. Persona moral (S. de R.L., S.A., S.A.S. en su caso) | Empresa | Limita responsabilidad; imagen | Costo de constitución y contabilidad mensual (estimar con contador); más obligaciones |
| D. Entidad en EE. UU. (p. ej. LLC) para usar Stripe EE. UU. | Fuera de este análisis | Cuenta Stripe EE. UU. (2.9 % + USD 0.30) | Un residente en México que controla una empresa extranjera tiene obligaciones propias (regímenes preferentes/informativas) y gastos de agente registrado: **solo con asesoría transfronteriza**; no se recomienda al inicio [ESTIMACIÓN]. |

**Cuenta personal de PayPal frente a empresarial**: recibir cobros de clientes con una cuenta personal infringe las condiciones de uso de PayPal y no admite micropagos ni suscripciones de comercio [ESTIMACIÓN: confirmar en el Acuerdo de Usuario]. Para vender se necesita la cuenta Business.

### 2.2 Requisitos de Stripe México [VERIFICADO support.stripe.com/questions/required-information-to-open-your-stripe-account-in-mexico, 2026-11-19]

- Tipos de negocio: S. de R.L., S.A., **Persona Física con Actividad Empresarial** y organización sin fines de lucro.
- **Nombre legal exactamente igual al del RFC.** RFC de persona física: 13 caracteres; en una persona física con actividad empresarial el RFC de empresa es **opcional**, pero **no** se debe escribir el personal en su lugar (da error).
- **CLABE de una cuenta bancaria mexicana en MXN**.
- Domicilio comercial en México, teléfono de soporte, descripción del negocio (uso interno), sitio web **opcional** según esa página (sirve el enlace de una tienda de aplicaciones o un perfil social); **con DD-13 el sitio oficial es parte del producto y Stripe puede revisarlo (§2.7)**.
- Del representante: % de propiedad, nombre legal, RFC personal, fecha de nacimiento y domicilio.
- La página no menciona constancia de situación fiscal ni el plazo de verificación; blogs sugieren que se pide documentación según normas del SAT: **confirmar al registrarse** [ESTIMACIÓN].

### 2.3 Lo que sí cambia si solo se usa PayPal

PayPal no elimina la obligación de declarar; reduce el trámite de apertura (cuenta Business con datos del titular), pero el ingreso sigue siendo gravable. No se pudo verificar qué datos fiscales pide PayPal México para retirar a un banco. [ESTIMACIÓN: se espera nombre, CURP/RFC y cuenta bancaria; confirmar.]

### 2.4 Qué retiene o reporta cada plataforma (verificar)

Las plataformas digitales intermediarias de bienes/servicios entre terceros tienen retención de ISR/IVA en México; **una pasarela de pagos no es un marketplace**, por lo que no se esperan retenciones sobre cobros de suscripciones propias [ESTIMACIÓN, no verificado]. Preguntar al contador si Stripe/PayPal reportan los ingresos al SAT y cómo conciliarlos con los CFDI.

### 2.5 Preguntas para llevar a un contador (no se responden aquí)

1. ¿Qué régimen (RESICO u otro) conviene dado que no hay costos deducibles importantes, y cuál es mi límite? ¿Conviene persona moral desde el inicio?
2. IVA: las ventas a clientes **en México** llevan 16 %; ¿las ventas a clientes **del extranjero** de una licencia/suscripción de software por internet califican como exportación de servicios a tasa 0 % (LIVA art. 29 y art. 58 del Reglamento: servicio aprovechado en el extranjero, cliente sin establecimiento en México, pago desde el exterior)? ¿Aplica a consumidores finales (B2C) y cómo se acredita con pagos de miles de personas?
3. ¿Debo emitir CFDI a cada cliente mexicano que lo pida? ¿Qué CFDI global o de exportación emito para cobros en el extranjero? ¿Con qué tipo de cambio (DOF/Banxico) se registra un cobro en USD?
4. ¿Cómo se declaran los depósitos de Stripe (MXN) y PayPal? ¿IVA sobre sus comisiones, acreditable?
5. ¿Tengo obligación de registrarme o retener impuestos en otros países (EE. UU., Chile, Colombia, etc.) como proveedor extranjero? ¿Qué riesgo de omitirlo con ventas pequeñas?
6. ¿Cómo trato el programa de referidos (cupones y días regalados) y los reembolsos fiscalmente?
7. Aviso de privacidad, retención de datos de facturación y datos de menores (doc 09): ¿qué obligaciones surgen al facturar?
8. ¿Qué cambia si más adelante hay versión web con dos planes y un VPS en Europa (establecimiento permanente, IVA UE)?

### 2.6 Impuestos al vender fuera de México

**EE. UU. (nexo económico)**: desde Wayfair (2018) los estados con impuesto a las ventas pueden exigir el registro al superar un umbral de ventas o transacciones. Lo más común es **USD 100 000 o 200 transacciones al año por estado**; California, Texas y Nueva York usan USD 500 000 (NY además 100 transacciones); Alabama 250 000; Illinois eliminó el criterio de 200 transacciones desde 2026-01-01 [secundarias: mysalestaxfirm, taxcloud, 2026; **verificar por estado**]. Además, la **imposición de software por suscripción varía por estado**: algunos gravan descargas y SaaS, otros no; California gravaría el SaaS desde 2027-01-01 según una fuente secundaria [no verificado]. Con USD 1.99, **un estado con regla de 200 transacciones se cruza con ~17 suscriptores mensuales** (17 × 12 = 204 cobros), pero solo importa si ese estado grava el producto. Un proveedor extranjero sin presencia en EE. UU. sigue sujeto a estas reglas de nexo; no se encontró régimen especial [ESTIMACIÓN].

**LATAM (IVA a servicios digitales de proveedores extranjeros)** [secundarias: trykintsugi, 1d3, vatcalc, CIAT 2025; **verificar en cada autoridad**]:

| País | Tasa / régimen | Mecanismo |
|---|---|---|
| México | 16 % (si el dueño es residente, rige su propio IVA, §2.5) | CFDI y declaración |
| Chile | 19 % | Sin umbral desde la primera venta; intermediarios de pago pueden retener |
| Colombia | 19 % | Registro ante la DIAN o retención en el canal de pago |
| Argentina | 21 % (23 % en ciertos casos) | Lo cobra el emisor de la tarjeta al comprador, según una fuente |
| Perú | 18 % | Registro ante la SUNAT para vendedores digitales extranjeros desde dic-2024 (una fuente) |
| Costa Rica / Ecuador | 13 % / 15 % | Registro voluntario/obligatorio sin confirmar |
| Uruguay | Impuesto a la renta de no residentes ~12 % (CIAT), no IVA | Retención sin confirmar |
| Brasil | Nuevo régimen CBS/IBS, decreto del 2026-04-30, incluye proveedores digitales extranjeros | Detalle del IBS pendiente |

**Cómo lo maneja cada opción**

| Opción | EE. UU. | LATAM | Costo |
|---|---|---|---|
| Stripe directo, sin cobrar impuestos | El dueño decide cuándo registrarse | El dueño asume el riesgo | 0 |
| Stripe Tax (sin código) | Calcula y recauda; **el registro y la declaración los hace el dueño** | Idem | 0.5 % del cobro; por API MXN 9.43 por transacción (26 % de USD 1.99: descartado) [VERIFICADO doc 18 §6.1] |
| MoR (Paddle/Polar) | Lo gestiona el MoR | Lo gestiona el MoR | Se paga con el 30 % a USD 1.99 |
| Stripe Managed Payments | MoR de Stripe | 75+ países (lista no verificada) | +3.5 % |
| No cobrar en ese país | Sin obligación | Sin obligación | Pierde mercado |

El impuesto lo paga el comprador (se suma o se incluye en el precio). Si el precio es «con impuesto incluido» y el dueño decide absorber el 13-21 %, el neto de USD 1.99 cae a ~1.3-1.4 en esos países.

### 2.7 Qué pide Stripe para aprobar el sitio y activar la cuenta (DD-13)

**[C1, contrato provisional]** El sitio sigue siendo requisito de Stripe. Con DD-14 la app **no está firmada**, y eso no condiciona el cobro ni se presenta como aviso previo al pago.

Con DD-13 la suscripción se compra en el sitio web oficial, no en la app: el sitio es lo que Stripe ve. Lectura del 2026-11-20 de la documentación oficial (extractor automático: reconfirmar al activar).

| Qué pide Stripe | Fuente | Dónde se cubre en el plan |
|---|---|---|
| **Verificar la empresa en el Dashboard** con información de la empresa, del producto y de su relación con el negocio (KYC); Stripe puede pedir más información o verificación al usar más servicios | **[VERIFICADO docs.stripe.com/get-started/account/activate, 2026-11-20]** | Q1, §2.1-§2.2 |
| **Información pública** que ven los clientes en extractos y recibos: nombre del negocio y **URL del sitio web**, correo, teléfono y domicilio de soporte, **URL del sitio de soporte** y texto de descripción del cargo | **[VERIFICADO]** activate | W1 (contacto), X7 (correo del dominio), 18 §10.10 |
| **Descripción del cargo en el extracto** de 5 a 22 caracteres, con al menos 5 letras y sin algunos caracteres especiales; Stripe recomienda publicar en el sitio lo que verá el cliente | **[VERIFICADO]** docs.stripe.com/get-started/account/checklist | W1 (página de planes), X2 |
| Lo que el **sitio** debe tener: descripción clara de lo que se vende; **moneda** explícita en los precios; **contacto** de atención con canales directos (correo, teléfono o chat, no solo formularios); **políticas de reembolso y de cancelación de suscripciones**; restricciones legales o de exportación; **política de privacidad**; **dirección comercial**; **condiciones de promociones y descuentos**; HTTPS y protección contra pruebas de tarjetas; logotipos de tarjetas aceptadas. Si el sitio no es claro, Stripe puede contactar y pedir cambios | **[VERIFICADO docs.stripe.com/get-started/checklist/website, 2026-11-20]** | **W1** (landing, planes, legales, contacto, descarga), X4 (textos) |
| Revisar la **lista de negocios restringidos y prohibidos**: los restringidos requieren diligencia adicional. La lista menciona contenido generado por IA **solo** dentro de contenido para adultos (prohibido); no menciona clonación de voz ni deepfakes ni suscripciones de software como categoría | **[VERIFICADO stripe.com/legal/restricted-businesses, 2026-11-20]** | Política de uso aceptable (doc 09, 13): dejar explícito que no se produce contenido para adultos [ESTIMACIÓN: describir el producto como generador de videos de historias] |
| 2FA en la cuenta de Stripe (se recomienda llave de acceso o de seguridad), claves API restringidas, revisar disputas y fraude | **[VERIFICADO]** account/checklist y activate | X2, X3 |

**Lo que no se verificó:** si Stripe México exige el sitio para activar la cuenta (la página de requisitos de México lo marcaba opcional el 2026-11-19, §2.2); las reglas de las redes de tarjetas para cobros recurrentes (la lista de Stripe remite a Visa y Mastercard) [PREVIO: términos de renovación claros antes del pago, ver 18 §10.9]; el alcance PCI de Checkout alojado [PREVIO: el mínimo, porque los datos de tarjeta no tocan los servidores de Ferimenty].

**Orden consecuente:** comprar el dominio (A0, acción del dueño) → DNS, TLS y correo (X7) → publicar el sitio con planes, políticas y contacto (W1, textos de X4) → activar Stripe y completar la verificación → cobrar. Hasta tener el dominio, el sitio y la verificación, X2 trabaja en modo de prueba.

## 3. Recomendación por fases

| Fase | Qué se activa | Condición de entrada | Notas |
|---|---|---|---|
| **0. Antes de cobrar** | Alta fiscal (§2.1) con contador; cuenta bancaria MXN con CLABE; **dominio y sitio web oficial (§2.7)**; revisar §2.5. Apple Developer (§4) **no se contrata** (DD-14) | — | Sin esto no hay cobro legal ni licencia comprobada |
| **1. Lanzamiento** | **Stripe México** con Billing: tarjetas en USD (global) y en MXN (México); plan anual como ancla; checkout limitado a **México + EE. UU.** y los países que el contador autorice; Radar básico | Cuenta Stripe aprobada | Si Stripe pide UN solo país de liquidación: MXN. El +2 % de conversión afecta a todo cobro en USD |
| **1b. En paralelo** | **Solicitar micropagos en PayPal Business** (contactar a PayPal; quedan para todos los cobros) | Cuenta Business verificada; ticket promedio < ~USD 10 (si el anual pesa mucho, revisar) | A USD 1.99 ahorra ~4-5 puntos frente a Stripe; usar **solo si** aprueban y el saldo no se retiene. Suscripciones de PayPal y las de Stripe se sincronizan al motor de derechos (doc 18 §10.5) |
| **2. Con tracción (≥ 20 pagantes)** | Reabrir países LATAM tras la revisión fiscal; evaluar Stripe Managed Payments o Polar para el impuesto; (sin firma, DD-14: no se contrata certificado OV) | Contador + pagantes | |
| **3. Web (2 planes)** | Mismos carriles; reconsiderar IVA UE si se vende en Europa | Doc 18 Fase B | Europa opcional: no activar hasta tener IVA resuelto o MoR |

**¿PayPal como segundo método vale la pena? (DD-16: ya está decidido; esto queda como justificación).** Sí, si aprueban micropagos: reduce la comisión mensual y es el método preferido de algunos compradores. No como método único: exige solicitud, hay conflicto en las tarifas publicadas, fondos y disputas más riesgosos, y no se verificó la cobertura LATAM.

**¿Anual protagonista?** Sí como ancla (comisión de ~6-9 %, flujo de caja inmediato, menos disputas por renovación), pero **sin esconder el mensual**: una conversión mayor del mensual de USD 1.99 puede valer más que un anual poco elegido. Con la tarifa fija de Stripe (MXN 3 ≈ 0.17 USD = 8.4 % de USD 1.99, 9.7 % con IVA), el mensual sigue siendo viable; el anual baja la fija a ~1 %.

**Precios por país** (tipo de cambio supuesto 18 MXN/USD):

| Mercado | Mensual | Anual | Razón |
|---|---|---|---|
| México (tarjeta MX) | MXN 35 (≈ USD 1.94) | MXN 269 (≈ USD 14.94) | Evita +0.5 % y +2 % de conversión |
| EE. UU. | USD 1.99 | USD 14.99 | Referencia |
| Resto de LATAM | USD 1.99 | USD 14.99 | No hay descuento por país: el mínimo viable es ~USD 1.50 (tarifa fija); bajar el precio hunde el neto (doc 18 §6.1: 1.49 → 24 % de comisión) |
| Europa (opcional) | EUR 1.99 / 14.99 | | Solo con IVA UE resuelto |

**Si Stripe no acepta la cuenta del dueño**: (1) reintentar con RFC y nombre exactos y una descripción clara del producto (software con licencia, sin contenido de riesgo); (2) escribir a soporte de Stripe con el caso; (3) abrir **PayPal con micropagos** como único método temporal (sin ello el neto es 1.46-1.54); (4) **Polar** (lista México como país de retiro; 5 % + USD 0.50, ~30 % a USD 1.99) con anual como oferta principal; (5) tiendas (15 %); (6) Stripe vía entidad estadounidense solo con asesoría transfronteriza (§2.1 D). No usar Mercado Pago como solución LATAM.

## 4. Firma de código

> **DD-14 (2026-11-20): NO HABRÁ FIRMA DE CÓDIGO.** El dueño no contrata Apple Developer ni certificados de Windows; la app se distribuye sin firma oficial de forma permanente por ahora y el cobro no depende de ella (DD-13). **Esta sección se conserva como referencia opcional futura** (costos, requisitos y qué cambiaría si algún día se reevaluara); no es una recomendación vigente. Guía para el usuario: [guía de instalación](guia-instalacion-sin-firma.md); medidas permanentes: doc 19 §7.4, RE-40..RE-45.

### 4.1 Costos y requisitos

| Plataforma | Opción | Costo | Requisitos / disponibilidad | Estado |
|---|---|---|---|---|
| macOS | **Apple Developer Program** | **USD 99/año** (precio local mostrado al inscribirse; MXN 1,749 según un blog, no verificado) [VERIFICADO developer.apple.com/programs/enroll, 2026-11-19] | Persona física: Apple Account con 2FA, mayor de edad, **nombre legal exacto**, correo, teléfono y dirección sin apartado postal. Organización: entidad legal, **D-U-N-S**, dominio y sitio web | Tiempo de aprobación no indicado; habitualmente de horas a unos días [ESTIMACIÓN] |
| macOS | Firma Developer ID + **notarización** | Incluida con la membresía; la notarización es gratuita y tarda minutos [ESTIMACIÓN, conocimiento previo; la página de inscripción no la menciona] | Hardened runtime; sin entitlements innecesarios (doc 18 §9.12) | Una persona física aparece con su **nombre legal** como firmante: considerar si se quiere publicar [ESTIMACIÓN] |
| Windows | **Azure Artifact Signing** (antes Trusted Signing) | USD 9.99/mes | **Organizaciones: EE. UU., Canadá, UE, Reino Unido. Individuos: solo EE. UU. y Canadá** [VERIFICADO learn.microsoft.com/windows/apps/package-and-deploy/code-signing-options, actualizado 2026-11-10] | **No disponible para un individuo ni para una empresa en México** |
| Windows | Certificado **OV** | USD 150-300/año (Microsoft); en revendedores de Certum ~USD 99-115/año [VERIFICADO MS Learn; precio Certum secundario] | Validez máxima 460 días desde 2026-03-01 (DigiCert emite 459); clave en HSM o token/nube [VERIFICADO cabforum.org, DigiCert, 2026-11-19] | Validación de identidad de varios días hábiles |
| Windows | Certificado **EV** | USD 400+/año | Desde 2024 **ya no evita** el aviso de SmartScreen | No recomendado |
| Windows | **SignPath Foundation** | Gratis | **Solo proyectos de código abierto calificados** [VERIFICADO MS Learn] | No aplica a Ferimenty (cerrado) |
| Windows | **Microsoft Store (MSIX)** | Firma gratis; Microsoft re-firma el paquete; registro individual gratis [VERIFICADO MS Learn 2026-11-10; registro gratis: secundarias] | Cumplir la certificación; para `.exe`/MSI la firma la pone el desarrollador con una CA de la lista de Microsoft | Sin aviso de SmartScreen en instalación desde la Store |
| Mac App Store | Distribución en tienda | 15 % (ver §1.1) | Sandbox: probable inviabilidad con ffmpeg/Chromium/Ollama [ESTIMACIÓN] | No recomendado |

### 4.2 Qué cambia en la instalación sin firmar

- **macOS**: un binario descargado y no notarizado muestra «no se puede abrir» o «está dañado». Apple documenta el camino: intentar abrir, ir a Ajustes del Sistema > Privacidad y seguridad y pulsar «Abrir de todos modos» [VERIFICADO support.apple.com/102445, versión de 2026-05-27, leído el 2026-11-20; capturas de macOS Sequoia, no menciona macOS 26 ni Control-clic]. Desde macOS Sequoia **se eliminó el atajo de Control-clic** [secundarias: macrumors, appleinsider, 2024-08-06]; la duración del botón tras el intento no está documentada por Apple. En Apple Silicon un binario arm64 sin firma ni ad-hoc no se ejecuta [ESTIMACIÓN].
- **Windows**: SmartScreen muestra «Windows protegió su PC»; hay que pulsar «Más información > Ejecutar de todas formas». Los bloqueos son más duros sin firma y en equipos de empresa. Con certificado nuevo **el aviso también aparece hasta que se acumule reputación** (OV, EV y Artifact Signing; ya no hay salto instantáneo) [VERIFICADO MS Learn 2026-11-10].
- Para un público general que paga USD 2 el costo en conversión y soporte es alto y no está cuantificado. **No es bloqueante del cobro** (DD-13: la compra ocurre en el navegador, no en la app) **y, con DD-14, es permanente**: se trata como fricción de instalación y de confianza y como riesgo de builds manipulados, y se mitiga con la guía y RE-40..RE-45 (§4.4).

### 4.3 Recomendación y umbral (historial; DD-14 no firma)

> Tabla de referencia opcional futura. **DD-14: ninguna de estas filas se contrata.**

| Decisión | Cuándo | Costo anual | Razón |
|---|---|---|---|
| **Apple Developer + notarización** | **No se contrata (DD-14).** Historial: DD-9 lo exigía antes del cobro y DD-13 lo dejó como recomendación; referencia futura: 12 pagantes sostenidos (equilibrio con Apple + Store; 19 con OV) o un disparador, §4.4 | USD 99 (~8.25/mes) ≈ **6-7 pagantes** de equilibrio | Antes, Gatekeeper «rompía la compra» en la app; con DD-13 la compra es en la web, y la firma reduce la fricción de instalación y el riesgo de builds manipulados |
| **Windows por Microsoft Store (MSIX) con cobro propio** | Desde el lanzamiento en Windows, si la app cumple la certificación | 0 (comisión 0 % si se usa cobro propio, según MS Learn) | No hay certificado ni aviso de SmartScreen |
| Windows `.exe` directo con certificado OV | A partir de **~20 pagantes** o cuando soporte reporte que SmartScreen frena las descargas | ~USD 100-300 | Se amortiza con ~7-20 pagantes; la reputación tarda en acumularse, así que empezar el trámite antes |
| EV | No | — | Sin ventaja desde 2024 |

Riesgo: la app Windows empaquetada en MSIX que lanza procesos y servidores locales requiere pruebas de compatibilidad (capacidad `runFullTrust`) [ESTIMACIÓN]. Probar antes de prometerlo.

### 4.4 Sin firma, permanente (DD-14); con firma solo como referencia

El dueño decidió no firmar y cobrar igualmente: el pago ocurre en la web (Checkout alojado) y la app no cobra (DD-13). Qué cambia entre el escenario base y una eventual firma futura:

| Tema | **Sin firma (escenario base, DD-14)** | Con firma (solo referencia opcional futura) |
|---|---|---|
| Costos fijos (Fase A, doc 18 §6.3) | **USD 7.2/mes** (incluye dominio, ~EUR 1.25 por verificar) | + USD 8.25 (Apple) → 15.45 con Store; 25.03 con OV |
| **Equilibrio de pagantes** (c = 1.32; doc 18 §6.5) | **6** sin contador; **29** con contador | 12 (Apple + Store) y 19 (Apple + OV); con contador 35 y 42 |
| Instalación | Advertencias de Gatekeeper y SmartScreen; guía de instalación y RE-43; aviso «la app no está firmada» en la página de planes | Sin advertencia de Gatekeeper; SmartScreen sigue sin reputación al inicio |
| Riesgo de builds manipulados | Mayor; compensado con RE-40..RE-45 permanentes y con que la app nunca pide contraseña ni datos de pago | Menor (el sistema verifica el firmante) |
| Reembolsos y disputas por fallos de instalación | Posible aumento, no cuantificado | Menor |

Criterio de reevaluación futura (decide el dueño; sin obligación de firmar) [ESTIMACIÓN]: demanda o ingresos que lo justifiquen (referencia: 12 pagantes sostenidos dos meses), un build manipulado de terceros, caída medible de instalaciones por las advertencias, o un antivirus o medio que marque la app. Las cifras salen de §5 y del doc 18 §6.5; no se añaden cifras nuevas.

## 5. Impacto en la economía del doc 18

**Supuestos**: Stripe México; mezcla de tarjetas 25 % MX / 50 % EE. UU. / 25 % LATAM; 70 % mensual (netos 1.70/1.64) y 30 % anual (14.05/13.61); neto mezclado ponderado **1.50 USD** por pagante-mes antes de deducciones (el doc 18 usaba 1.45); deducciones del doc 18 (0.10 reembolsos/disputas + 0.08 variable): **c = 1.32** [ESTIMACIÓN]. Costos fijos: Fase A del doc 18 = 7.2; contador (supuesto **MXN 540 ≈ USD 30/mes**, sin base) = 30. Solo para la referencia con firma: Apple = 99/12 = 8.25; Windows Store = 0; OV Certum (~USD 115) = 9.58.

**Escenario base (DD-14): sin firma ni Apple.** Fórmula: `margen = N × c − F`; equilibrio `N* = ceil(F / c)`.

| Pagantes | Ingreso neto (N × 1.32) | **Base: F = 7.2** (sin firma, sin contador) | Base + contador: F = 37.2 | Ref. futura S1: F = 15.45 (Apple + Store) | Ref. futura S2: F = 25.03 (Apple + OV) | Ref. futura S3: F = 55.03 (S2 + contador) |
|---|---|---|---|---|---|---|
| 6 | 7.92 | **+0.72** | -29.28 | -7.53 | -17.11 | -47.11 |
| 20 | 26.40 | **+19.20** | -10.80 | +10.95 | +1.37 | -28.63 |
| 50 | 66.00 | **+58.80** | +28.80 | +50.55 | +40.97 | +10.97 |
| 200 | 264.00 | **+256.80** | +226.80 | +248.55 | +238.97 | +208.97 |
| Equilibrio | | **6 pagantes** | **29** | 12 | 19 | 42 |

(Márgenes recalculados el 2026-11-20 con c = 1.32; las columnas S1-S3 coinciden con la tabla anterior salvo redondeo a dos decimales.)

Doc 18 Fase A sin firma ni contador (escenario base, DD-14): 7.2 / 1.32 = 5.5 → 6 pagantes (igual al 18). Con contador: 37.2 / 1.32 = 28.2 → 29. Fase B del doc 18 (F=53.2) más firma de Apple (8.25) = 61.5 → 47 pagantes con c=1.32 (sin contador; con Store). **Una eventual firma duplicaría o triplicaría el equilibrio de la Fase A (de 6 a 12 o 19) y el contador lo multiplica; DD-14 evita el gasto en firma; el contador se paga aunque se use PayPal.**

Sensibilidad: si PayPal micropagos se aprueba y se desvía la mitad de los pagantes, c sube ~0.05-0.07 por pagante (neto mensual 1.73 frente a 1.64). Si la mezcla es 50 % anual, el neto mezclado baja a ~1.40 y c a ~1.22 (el mensual rinde más por mes que el anual: 1.64 contra 1.13 por mes), aunque mejora el flujo de caja y reduce la rotación. El anual no mejora el equilibrio mensual: **ayuda en fiabilidad (cobro adelantado, menos disputas), no en margen por pagante**.

**Escenario base sin firma (DD-14):** el equilibrio es 6 (F = 7.2) y con contador 29 (F = 37.2); la firma (Apple + Store 12, Apple + OV 19, con contador 35 y 42) es solo referencia opcional futura. **Premium local sin tope (DD-12):** el costo marginal por pagante en local es ≈ 0 sin importar el uso, por lo que `c` no depende de cuántos videos genere; el equilibrio depende solo de costos fijos, comisiones y reembolsos. El sitio web no suma costo fijo propio si se sirve desde el host de Cloud [ESTIMACIÓN].

## 6. Cambios que debía recibir el doc 18 (integrados el 2026-11-20)

> Historial: los puntos 4 y 6 hablan de Apple y de 12 pagantes; **DD-14 los sustituye** (no hay firma; equilibrio base de 6 pagantes).

1. **§0 punto 2 y §6.1-§6.2**: reformular «solo Stripe directo» → Stripe México como principal, **PayPal micropagos como alternativa más barata a USD 1.99** (hay que solicitarla); incorporar la tabla §1.3 de este documento (neto por tipo de tarjeta) y la cuenta mexicana con tipo de cambio 18 y IVA sobre comisiones (supuesto).
2. **§6.1 nota 1 y fila de PayPal**: PayPal México tiene tarifa en disputa entre fuentes (3.95 % + MXN 4.00 en la página oficial MX frente a 3.40 % en el PDF 2026-05-28); marcar como **no verificado** hasta consultar la cuenta.
3. **§6.2 (MoR)**: agregar **Stripe Managed Payments (+3.5 %)** como plan B fiscal (no verificado para México) y confirmar Lemon Squeezy: altas cerradas desde 2026-11-16, cese el 2027-03-31; Paddle exige contactar para productos < USD 10.
4. **§6.3 costos fijos**: añadir Apple Developer (USD 99/año), certificado OV (opcional, ~USD 100-300/año) o Microsoft Store (0), y contador (opcional, ~USD 30/mes por supuesto); cambiar el equilibrio de la Fase A a **12 pagantes** (o 19 con OV, 42 con contador) y el de la Fase B a ~47.
5. **§6.5**: reemplazar c = 1.27 por 1.32 con la mezcla de este documento, o dejar ambos escenarios; precisar que el anual aporta flujo de caja, no margen.
6. **§9.12 y Q13/Q14**: responder Q13 (Apple: USD 99, persona física con nombre legal, Developer ID + notarización) y Q14 (**Azure Artifact Signing no disponible para México**; ruta: Microsoft Store/MSIX o OV); mencionar que sin firma Sequoia exige «Abrir de todos modos».
7. **Q1 y §5-§6 (cuenta de Stripe)**: añadir la decisión de alta fiscal (§2.1) y la lista de preguntas para el contador (§2.5); la persona moral **no** es obligatoria para Stripe México.
8. **§6.1 notas**: aclarar que OXXO no admite recurrencia (solo pago único del anual); SPEI y MSI en Billing están sin verificar.
9. **§10.5-§10.6**: soportar **dos proveedores de pago** (Stripe y PayPal) en el motor de derechos si se activa PayPal, con idempotencia por proveedor; agregar tasa de disputas como alerta (doc 18 §10.7).
10. **§13 riesgos / §15 supuestos**: nuevos riesgos (rechazo de la cuenta de Stripe, retención de PayPal, IVA/nexo en destino, SmartScreen sin reputación); supuestos nuevos: tipo de cambio 18, IVA sobre comisiones 16 %, mezcla de tarjetas, contador USD 30/mes.
11. **§16 preguntas**: ¿alta fiscal ya hecha? ¿se publica el nombre legal como firmante en Apple? ¿países de venta en Fase 1?
12. **§17 fuentes**: añadir las del §7 de este documento.

## 7. Fuentes y fechas (todas leídas o consultadas 2026-11-19)

Oficiales leídas: support.stripe.com (requisitos de cuenta en México); **(2026-11-20)** docs.stripe.com/get-started/account/activate, /account/checklist y /checklist/website, y stripe.com/legal/restricted-businesses (§2.7); stripe.com/mx/pricing e docs.stripe.com/currencies (vía doc 18 §6.1); paypalobjects.com/marketing/ua/OA/merchant-fees/es-MX-052826.pdf (actualizado 2026-05-28; contenido de «todos los demás mercados», no se confirmó el cuadro específico de México); paypal.com/mx y /us fee pages (403: solo extractos del buscador); developer.apple.com/programs/enroll; learn.microsoft.com/windows/apps/package-and-deploy/code-signing-options (actualizada 2026-11-10); paddle.com/pricing; polar.sh/docs/merchant-of-record/fees y /supported-countries (extractos de búsqueda); docs.stripe.com/payments/oxxo (extracto); cabforum.org y knowledge.digicert.com (validez 460/459 días).
Secundarias (sin confirmar en oficial): blogs contables 2026 sobre RESICO (alegra, carbajalcontadores, pluxee); mysalestaxfirm, taxcloud (nexo EE. UU.); trykintsugi, 1d3, vatcalc, CIAT 2025 (IVA digital LATAM); makatea y atempora (Mercado Pago y PayPal MX); checkoutpage.com, freemius.com y techstartups.com (cierre de Lemon Squeezy, 2026-11-16); dodopayments, paymentreview (Stripe Managed Payments); adapty y revenuecat (Small Business Program); macworld, mjtsai (Gatekeeper en Sequoia); my-ssl.com y datassl.com (precio Certum); wnhub.io y techcrunch (registro gratis en Microsoft Store).

**Datos no verificados que condicionan decisiones**: tarifa real de PayPal México (nacional e internacional) y su micropago; reservas de PayPal; IVA sobre comisiones de Stripe y PayPal; SPEI/MSI en suscripciones; elegibilidad de México en Stripe Managed Payments; tarifa de suscripciones de Mercado Pago y su alcance LATAM; umbrales y gravabilidad por estado y país; precio y plazo de la inscripción de Apple en México; precio real del certificado OV; compatibilidad MSIX de la app.
