# 23 - Hosting barato y gratis: landing, API, cuentas y base de datos

Fecha: 2026-11-20. Alcance: solo documentación e investigación; no toca código ni crates. Complementa el [doc 18](18-plan-suscripcion-referidos-y-proteccion.md) §5-§6 (backend, economía, fases A/B/W), el [doc 10](10-almacenamiento-costos-y-proveedores.md), el [HANDOFF](contratos/HANDOFF-CODEX-CLOUD.md), el [contrato C1](contratos/CLOUD-C1.md) y el [doc 21](21-pagos-latam-usa-y-fiscal.md) §2.7. Nada de aquí decide por el dueño: es el insumo para la decisión de alojamiento de X3 y para la acción A0 (dominio, Q27).

**Contexto nuevo del dueño (2026-11-20).** En el servidor no habrá IA local ni render de video. El servidor hace solo: landing, acceso de usuarios, cuenta, código de invitación, membresía (Checkout y Portal de Stripe alojados, webhooks), canje de cupones y códigos, enlace de la app (PKCE y código de dispositivo con polling), licencias firmadas, tickets de video y lista de registro. Carga baja. Objetivo: el menor costo posible.

**Convención de fuentes.** `[VERIFICADO fuente + fecha]` = leído en la página oficial en esta sesión (2026-11-20; la herramienta de lectura resume la página, así que los números clave conviene reconfirmarlos al contratar). `[SECUNDARIO]` = blog, comparador o fragmento de buscador. `[ESTIMACIÓN]` = cálculo propio. USD 1 = EUR 0.87 (EUR 1 = USD 1.15, como el doc 18 §6.3). No se incluyó ningún dato personal del dueño en las búsquedas.

## 0. Resumen ejecutivo

1. **Todo gratis es técnicamente posible, pero no es lo que recomiendo para producción de cobro.** La combinación gratuita más sólida es front en Cloudflare Pages + API en Oracle Always Free (ARM, 2 OCPU y 12 GB hoy) + Atlas M0. Sus riesgos son concretos y verificados: Oracle **recorta** y **reclama instancias ociosas** (un servicio con carga baja cumple justo el criterio de «ocioso»), la capacidad A1 puede no existir en tu región de origen, Atlas M0 **no tiene copias de seguridad** (solo una vista previa privada) y limita a 100 ops/s, y los hosts gratuitos que «duermen» (Render, Railway) rompen webhooks, polling y login.
2. **Recomendación para la Fase A: Arquitectura C con Mongo propio**: Cloudflare (registrador, DNS, Pages para la landing, WAF/rate limiting, Turnstile, Email Routing, todo gratis) + **un VPS de 2-4 GB** con el binario Rust, Caddy y Mongo en replica set de un nodo + copias cifradas fuera del host. VPS candidato más barato verificado: **OVH VPS-1, USD 4.54/mes (2 vCPU, 4 GB, 40 GB NVMe, copia diaria de 24 h)**; alternativa de marca conocida: Hetzner CPX12 (EUR 9.99 en Helsinki, 2 GB). **Costo total ≈ USD 5.5-6.5/mes** frente a los USD 7.2 del doc 18 §6.3: el ahorro real frente al plan actual es de ~USD 1-2 al mes, no de USD 7. Equilibrio: **5 pagantes** (antes 6).
3. **Lo que sí conviene aprovechar gratis**: Cloudflare Pages (landing), DNS, DNSSEC, WHOIS privado, Email Routing, Turnstile; Resend Free; monitoreo de disponibilidad externo gratuito; y **Atlas M0 solo para desarrollo y staging**.
4. **Dominio**: `ferimenty.com` aparece **sin registrar** (RDAP de Verisign 404 y `NXDOMAIN`, comprobado 2026-11-20 en la noche de México; ver §5.1). No se registró nada. Cloudflare Registrar vende «al costo»: ≈ USD 11.17/año `[SECUNDARIO]`.
5. **Cambio de diseño que este análisis deja abierto**: el contrato exige `__Host-fsid` y un `api.` separado del sitio; con la landing en Pages y las páginas de cuenta en el binario hay que decidir en qué host viven las páginas de login y consentimiento (§7.3). No se resuelve aquí.

## 1. Requisitos técnicos reales del servicio

### 1.1 Qué corre y cuánto pesa

| Requisito | Detalle | Fuente |
|---|---|---|
| **Proceso siempre activo** | Sí. Hay un trabajador de webhooks con *lease* de 60 s y backoff (30 s, 2 min, 10 min, 30 min, 2 h, 6 h, 12 h, 24 h), una **reconciliación nocturna** de Stripe y a demanda, y los contadores de límites en `senales_tmp`. Un host que escala a cero pierde el reloj interno de esas tareas | [CLOUD-C1 §5](contratos/CLOUD-C1.md), HANDOFF X1/X2 |
| **Base de datos con transacciones** | Mongo en replica set (un miembro basta). Commit atómico de ledger y reserva, `/readyz` falla sin transacciones. Excluye almacenes sin transacciones multi-documento | HANDOFF §1 y X3 |
| **RAM del binario** | Un `axum` + driver de Mongo + Tokio, sin IA, ocioso: decenas de MB (≈ 20-60 MB RSS) `[ESTIMACIÓN]`; sin medición real hasta compilar el servicio. 256 MB alcanzan para el binario solo; **no** para Mongo | [ESTIMACIÓN] |
| **RAM de Mongo local** | Mongo 7/8 con un conjunto de trabajo pequeño: ≥ 1 GB solo para él; **2 GB como mínimo con binario + Caddy**, 4 GB cómodo (compilar en el VPS exige ≥ 2 GB: mejor compilar en CI y subir el binario) | [ESTIMACIÓN] |
| **Disco** | Datos + índices: decenas de MB hasta ~1.000 usuarios, centenares de MB hacia 10.000 (§3.5). 20-40 GB sobran; el espacio de copias es aparte | [ESTIMACIÓN] |
| **Conexiones salientes** | Mongo (TCP 27017 o 27017 TLS a Atlas), Resend (HTTPS 443), Stripe (HTTPS 443). **No se necesita puerto 25** (Resend por API HTTPS) | [doc 10 §4](10-almacenamiento-costos-y-proveedores.md) |
| **Webhooks entrantes (Stripe y PayPal Suscripciones)** | Dos receptores, mismo requisito de disponibilidad. **PayPal** reintenta ante cualquier no-2xx «hasta 25 veces durante 3 días»; si sigue fallando queda en *Failed* y se reenvía a mano desde el panel de eventos; ofrece verificación por CRC32 o por su endpoint verify-signature; la página no indica tiempo de espera ni versión de TLS [VERIFICADO developer.paypal.com/api/rest/webhooks, 2026-11-20]. La verificación de PayPal por API añade una **llamada saliente HTTPS a PayPal** por evento (o se usa CRC32 local). HTTPS con certificado válido; Stripe solo admite **TLS 1.2 y 1.3** y exige 2xx rápido (el contrato ya persiste antes de responder) | [VERIFICADO docs.stripe.com/webhooks, 2026-11-20] |
| **Tráfico** | Decenas de peticiones por usuario y día (doc 18 §5.1). 1.000 usuarios activos ≈ 0.3-0.5 req/s de media; 10.000 ≈ 3-5 req/s con picos de decenas | [ESTIMACIÓN] |
| **Correo** | Solo API HTTPS (Resend Free: 100/día y 3.000/mes; con A2F en cada login cubre ~50-90 usuarios activos; SES de respaldo desde ~180) | [doc 10 §4.3](10-almacenamiento-costos-y-proveedores.md), [VERIFICADO resend.com/pricing vía doc 18, 2026-11-19] |
| **Almacenamiento de objetos** | No hay: sin video ni imágenes en el servidor. Solo copias cifradas de Mongo | Contexto nuevo |
| **Nota de coherencia** | El HANDOFF §5 dice que «el servidor de X1/C6 es en Node» (IOP-1); el dueño indica **Rust con axum**. El contrato de bytes lo fija el crate Rust, así que no cambia nada de este análisis, pero conviene corregir esa frase del HANDOFF | HANDOFF §5 |

### 1.2 Qué pasa si el host «duerme» o cae

| Función | Efecto de una caída o de un arranque en frío | Mitigación del diseño actual |
|---|---|---|
| **Webhooks de Stripe** | En modo activo Stripe reintenta **hasta tres días con retroceso exponencial**; en modo de prueba solo 3 veces en unas horas; el reenvío manual funciona hasta 15 días (Dashboard) o 30 días (CLI) [VERIFICADO docs.stripe.com/webhooks, 2026-11-20]. Un arranque en frío de ~1 min (Render) hace que los primeros intentos fallen por tiempo de espera, pero no pierde el evento. **Riesgo real: caída > 3 días o endpoint deshabilitado por Stripe tras fallos continuos** | Reconciliación completa nocturna (CT-WH); alerta si hay `fallido` |
| **Polling de la app** (`/v1/app/suscripcion/estado`, código de dispositivo) | La app ve errores de red o 502 y debe reintentar con backoff. Con un host que duerme, el primer intento se pierde y el usuario ve «pagado pero no confirmado» hasta ~1 min | El cliente trata la red caída como «sin confirmar», no como «sin premium» |
| **Webhooks de PayPal** | Mismo patrón que Stripe: reintentos 3 días y reenvío manual, pero **la reconciliación nocturna también debe consultar PayPal** (suscripciones y transacciones), porque un evento perdido tras 3 días no se reenvía solo. Dos proveedores duplican la superficie de «evento perdido»; la regla de §6.3 punto 4 aplica a ambos | Reconciliación por proveedor (CT-WH extendido a PayPal, a definir en X2) |
| **Login** | **Falla cerrado** (el código por correo es el único camino; doc 10 §1.4): nadie entra a la cuenta, no se puede abrir Checkout ni Portal ni vincular una app nueva | Ninguna degradación posible; por eso la disponibilidad pesa más que ahorrar USD 5 |
| **Licencias y tickets** | Gratis: `exp ≤ iat + 48 h` y gracia sin red hasta 72 h. Premium: lease hasta 35 días + 3 de gracia. **Una caída de horas no afecta a premium; una caída > 48-72 h deja sin licencia a los usuarios gratis y no se emiten tickets** | Lease largo premium (DD-2) ya amortigua; **no hay amortiguación para el gratis más allá de 72 h** |
| **Tareas programadas y TTL** | El TTL de Mongo lo ejecuta el propio Mongo (cada ~60 s) y exige que Mongo esté vivo, no el binario. La reconciliación y la expiración de contadores dependen del binario siempre activo | Un host con «sleep» **no puede** garantizarlo sin un *ping* externo, que a su vez es frágil |

**Conclusión de requisitos:** hace falta un proceso 24/7 con disco persistente o una base gestionada, TLS válido en la entrada y un presupuesto de disponibilidad del orden de 99.5 % (≈ 3.6 h de caída al mes). Los hosts con «sleep» quedan fuera de producción de cobro.

## 2. Opciones de alojamiento

### 2.1 Front estático (landing, páginas legales, lista de registro)

La landing no cobra ni guarda datos de pago (Checkout alojado); la lista de registro y las páginas de cuenta hablan con la API.

| Opción | Precio y límites | Arranque en frío | Uso comercial | Riesgo / migración |
|---|---|---|---|---|
| **Cloudflare Pages** | Gratis: 500 builds/mes, 20.000 archivos, 25 MiB por archivo, 100 dominios [VERIFICADO developers.cloudflare.com/pages/platform/limits, 2026-11-20]. Solo las Functions cuentan contra Workers. Tráfico estático sin tope indicado en esa página (**no confirmado**) | Ninguno (CDN) | Permitido (sin restricción hallada) | Bajo: carpeta de archivos estáticos; migrar es copiar. Cloudflare empuja Workers Static Assets como sucesor `[SECUNDARIO]` |
| **GitHub Pages** | Gratis: sitio ≤ 1 GB, 100 GB/mes (blando), 10 builds/hora [VERIFICADO docs.github.com/pages/…/github-pages-limits, 2026-11-20] | Ninguno | **No permitido para negocio en línea, e-commerce o SaaS comercial** (misma página) | Descartado como sitio de un producto de pago |
| **Netlify Free** | 300 créditos/mes; 20 créditos por GB de ancho de banda; 15 por despliegue de producción [VERIFICADO netlify.com/pricing, 2026-11-20]. Términos comerciales **no** verificados | Ninguno | No verificado | Riesgo de agotar créditos con tráfico; sin ventaja sobre Cloudflare |
| **Vercel Hobby** | 100 GB de transferencia, 1 M de invocaciones [VERIFICADO vercel.com/docs/limits/fair-use-guidelines, 2026-11-12]. Hobby se describe como uso **personal y no comercial** en sus términos `[SECUNDARIO; no leído en esta sesión]` | Ninguno | Probablemente no | Descartado para un negocio |
| **Render Static** | Sitios estáticos gratuitos `[SECUNDARIO, no verificado en esta sesión]` | Ninguno | No verificado | Sin ventaja sobre Cloudflare |
| **Servido por el propio binario** (con Caddy delante) | Costo 0 adicional; ya está en el VPS | Ninguno si el VPS está activo | Sí | La landing cae con el API (Stripe ve el sitio caído en una caída); sin CDN: latencia mayor lejos del VPS; **simplifica el origen único** (§7.3) |

**Lectura:** Cloudflare Pages para la landing y legales (disponibilidad aunque el VPS caiga, algo valioso porque Stripe revisa el sitio); las páginas de login, consentimiento y cuenta las sirve el binario.

### 2.2 Back (binario Rust + axum)

| Opción | Precio real y límites | Siempre activo / frío | Persistencia, Docker | Región | Riesgos de política y cierre | Migrar |
|---|---|---|---|---|---|---|
| **Oracle Cloud Always Free (ARM A1)** | **2 OCPU y 12 GB** en total (1.500 OCPU-h y 9.000 GB-h/mes); 2 VM AMD Micro (1/8 OCPU, 1 GB, 50 Mbps); 200 GB de disco total; 5 copias de volumen; 10 TB/mes de salida [VERIFICADO docs.oracle.com/…/FreeTier/resourceref.htm, 2026-11-20]. Antes se ofrecían 4 OCPU y 24 GB; fuentes secundarias sitúan el recorte en 2026 (fecha exacta sin confirmar) | Siempre activo (VM completa) | Disco persistente; Docker o binario nativo, aarch64 | Solo en tu **región de origen**, que se fija al registrarse y no se cambia | **Reclamación de inactivas**: una instancia es «ociosa» si en 7 días el percentil 95 de CPU **y** la red **y** (solo A1) la memoria están < 20 % (misma página). Un servicio de carga baja lo cumple. Mitigación comunitaria: pasar a Pay As You Go (sin cargo mientras no se exceda lo gratis; **no confirmado oficialmente** que exima de la reclamación o de la falta de capacidad). Si se excede lo gratis en A1, las instancias se deshabilitan y se borran a los 30 días `[SECUNDARIO]`. Altas rechazadas y tarjetas no aceptadas son frecuentes en las reseñas `[SECUNDARIO]` | Alta: es una VM Linux normal |
| **Capacidad A1 («Out of host capacity»)** | Oracle lo describe como falta temporal de formas gratuitas en la región de origen; sugiere otro dominio de disponibilidad, esperar o pasar a cuenta de pago (misma página). Hay reseñas de **cientos o miles de intentos fallidos** `[SECUNDARIO]` | | | | **No se puede planificar un despliegue dependiente de conseguir una instancia** | |
| **Requisitos de cuenta** | Tarjeta de crédito o débito tipo crédito para verificar identidad; reseñas indican que las prepago y virtuales suelen rechazarse; retención temporal de importe `[SECUNDARIO; la FAQ oficial devolvió 403 y no se leyó]` | | | | | |
| **Google Cloud e2-micro «Always Free»** | 1 VM e2-micro por mes en **Oregon, Iowa o Carolina del Sur**, 30 GB de disco estándar y **1 GB de salida/mes** desde Norteamérica; Google «se reserva el derecho de cambiar la oferta con 30 días de aviso» [VERIFICADO docs.cloud.google.com/free/docs/free-cloud-features, 2026-11-20]. Especificaciones de la VM (≈ 1 GB de RAM, 2 vCPU compartidas) `[SECUNDARIO]` | Siempre activo | Disco persistente; Docker sí | Solo EE. UU. | 1 GB de salida es muy poco para una API con webhooks y correo (aunque el tráfico JSON sea pequeño, el exceso se cobra); 1 GB de RAM no alcanza para Mongo + binario | Alta |
| **AWS (capa gratuita actual)** | Plan gratuito con **hasta USD 200 en créditos y 6 meses**: la cuenta se cierra a los 6 meses o al agotar créditos [VERIFICADO aws.amazon.com/free, 2026-11-20]. No hay VM gratuita permanente | Siempre activo mientras dure | Sí | Todas | **No es una opción permanente.** Sirve para pruebas de 6 meses | Alta |
| **Fly.io** | shared-cpu-1x 256 MB: **USD 2.19/mes**; shared-cpu-2x 512 MB: USD 4.39; volumen USD 0.15/GB; IPv4 dedicada USD 2; salida USD 0.02/GB (NA y UE). La página oficial lista un **plan Free con USD 5/mes de uso incluido**, hasta 3 máquinas y 10 GB de snapshots, y **pide tarjeta** (la propia página es inconsistente sobre la tarjeta) [VERIFICADO fly.io/pricing.md, 2026-11-20]. Reseñas afirman que «no hay capa gratuita» para cuentas nuevas `[SECUNDARIO]`: contradicción sin resolver | Máquinas siempre activas (se puede desactivar autostop) | Volúmenes persistentes; Docker nativo | Varias (UE incluida) | Fly eliminó la capa gratuita antigua en 2024 `[SECUNDARIO]`: precedente de cambio; precio de RAM subido en octubre de 2026 `[SECUNDARIO]` | Alta (imagen Docker) |
| **Railway** | Plan Free: USD 1/mes de crédito, 1 vCPU y 0.5 GB máx., sin tarjeta; **duerme** tras 5-10 min; Hobby USD 5/mes con USD 5 de crédito; ~USD 10 por GB-mes de RAM y ~USD 20 por vCPU-mes; salida USD 0.05/GB [VERIFICADO railway.com/pricing, 2026-11-20] | Free duerme; Hobby siempre activo | Volúmenes, Docker | EE. UU., UE | Free **no sirve** (duerme); Hobby ≈ USD 5-7 con 512 MB: sin ventaja sobre un VPS | Alta |
| **Render** | Servicio web **Free: se apaga tras 15 min sin tráfico, arranque ≈ 1 min**, 750 h/mes, sin disco persistente, sin trabajos en segundo plano ni cron gratis, **bloquea puertos 25, 465 y 587**; Postgres gratis **caduca a los 30 días** [VERIFICADO render.com/docs/free, 2026-11-20]. Precios de instancias de pago no leídos (Starter ≈ USD 7 `[SECUNDARIO]`) | Free: frío de ~1 min | Sin disco en Free | EE. UU., UE | **Descartado**: arranque en frío, sin cron y sin disco | Alta |
| **Koyeb** | Una instancia web gratuita por organización: 512 MB, 0.1 vCPU, 2 GB SSD, Fráncfort o Washington; **tarjeta obligatoria** con retención de USD 29; Pro desde USD 29/mes [VERIFICADO koyeb.com/docs/faqs/pricing, 2026-11-20]. La página de precios anuncia que **Koyeb se une a Mistral AI** [VERIFICADO koyeb.com/pricing, 2026-11-20] | Sin confirmar escala a cero | Docker, 2 GB | UE y EE. UU. | **Riesgo de cambio de política** tras la adquisición; 0.1 vCPU es muy poco | Alta |
| **Cloudflare Workers (gratis)** | 100.000 peticiones/día, **10 ms de CPU por petición**, 50 subpeticiones; `connect()` de `cloudflare:sockets` permite TCP **saliente** y la documentación cita MongoDB entre los protocolos de base de datos, pero **no declara compatibilidad con drivers** y los sockets no se pueden crear en el ámbito global [VERIFICADO developers.cloudflare.com/workers/platform/limits y /runtime-apis/tcp-sockets, 2026-11-20]. El código corre como JS o **WASM**; el driver oficial de Mongo para Rust usa sockets y hilos de Tokio y **no se espera que compile al objetivo Workers** `[ESTIMACIÓN, no verificado]` | Sin arranque en frío, pero cada petición es un contexto nuevo | Sin disco | Global | **No corre el binario axum actual**: obligaría a reescribir el servicio (otro lenguaje o WASM) y a soportar TLS de Mongo por `connect()`. 10 ms de CPU no alcanzan para Ed25519 + JSON canónico + base de datos en una petición `[ESTIMACIÓN]`. Descartado | Muy baja |
| **Cloudflare Containers** | Requiere **Workers Paid (USD 5/mes)**; incluye 25 GiB-h de memoria, 375 vCPU-min y 200 GB-h de disco; excedente USD 0.0000025 por GiB-s y USD 0.000020 por vCPU-s; instancia `basic` = 1/4 vCPU, 1 GiB, 4 GB; se factura por 10 ms mientras corre y **escala a cero** [VERIFICADO developers.cloudflare.com/containers/pricing, 2026-11-20]. Siempre encendido costaría ≈ USD 5 + 6.3 (memoria) + 0.7 (disco) ≈ **USD 12/mes** `[ESTIMACIÓN]`. Entrada solo vía un Worker; **sin disco persistente** (necesitaría Atlas). Estado beta/GA no declarado en esa página | Frío al despertar | Efímero | Global | Más caro que un VPS y con frío; solo útil si todo lo demás ya estuviera en Cloudflare | Media |
| **Deno Deploy** | Free: 1 M de peticiones, 20 GiB de salida, 10 h de CPU activa; solo se menciona JavaScript/TypeScript; **aviso de cierre en abril de 2027** en la página (alcance exacto sin aclarar) [VERIFICADO deno.com/deploy/pricing, 2026-11-20] | | Sin binarios Rust | | **Descartado**: no ejecuta el binario y anuncia cierre | Muy baja |

### 2.3 VPS baratos (2026)

Precios mensuales de las páginas oficiales leídas hoy; los impuestos (IVA UE) dependen del país del cliente y **no se verificaron** para México `[ESTIMACIÓN: fuera de la UE suelen cobrarse sin IVA, confirmar al comprar]`.

| Proveedor y plan | vCPU / RAM / disco | Precio mensual | País o región | Notas | Fuente |
|---|---|---|---|---|---|
| **OVH VPS-1** | 2 / 4 GB / 40 GB NVMe | **USD 4.54** («desde»; sin compromiso para la copia gratis de 1 mes; compromisos de 6 o 12 meses dan meses gratis de backup) | Ubicaciones no leídas | Tráfico ilimitado, 500 Mbps, **copia diaria de las últimas 24 h** incluida | [VERIFICADO ovhcloud.com/en/vps, 2026-11-20] |
| **Contabo Cloud VPS 4** | 4 / 8 GB / 100 GB SSD | **EUR 5.50** (≈ USD 6.3; la página muestra dos precios por formato ambiguo; setup solo en mensual de este plan) | 11 ubicaciones (UE, Reino Unido, EE. UU., Singapur, Japón, India, Australia) | Contrato mínimo 1 mes; salida «uso justo». CPU compartida con variación (doc 10 §1.2) | [VERIFICADO contabo.com/en/vps, 2026-11-20] |
| **Hetzner CPX02** | 1 / 1 GB / 20 GB | **EUR 5.49** (Helsinki) o 6.49 (Alemania), sin IVA | Finlandia, Alemania, EE. UU., Singapur | 1 GB: solo para el binario + Caddy con **Atlas** como base. La línea «Cost-Optimized» figura «Currently not available» | [VERIFICADO hetzner.com/cloud/regular-performance, 2026-11-20 y /cloud, mismo día] |
| **Hetzner CPX12** | 1 / 2 GB / 40 GB | **EUR 9.99** (Helsinki) o 11.99 (Alemania), sin IVA | idem | Primera opción viable con Mongo local; subió dos veces en 2026 (abril y 15 de junio) `[SECUNDARIO]` | [VERIFICADO hetzner.com/cloud/regular-performance, 2026-11-20] |
| **Netcup VPS 500 G12.5** | 2 / 4 GB / 64 GB | **EUR 8.26 sin IVA** (EUR 9.50 con IVA 19 %) con contrato de 12 meses (24 meses -26 %, 1 mes: ≈ 13 % más) | Viena, Núremberg, Ámsterdam, EE. UU., Singapur | Ubicación fija tras el alta | [VERIFICADO netcup.com/en/server/vps, 2026-11-20] |
| **DigitalOcean Droplet** | 1 / 512 MiB / 10 GiB; 1 / 1 GiB; 1 / 2 GiB | **USD 4; 6; 12**; copias +20 % semanal o +30 % diaria | Global | 512 MiB: solo binario; 2 GiB para Mongo local = USD 12 + copia | [VERIFICADO digitalocean.com/pricing/droplets, 2026-11-20] |
| **Hostinger KVM 1** | ≈ 1 / 4 GB (según fuentes) | Promo ≈ USD 6.49 por 24 meses; **renueva a USD 11.99** | Global | El precio de renovación es ~2x el promocional (doc 10 §1.2) | [SECUNDARIO, 2026] |

**Lectura:** por USD 4.5-6.3 se consigue un VPS de 4-8 GB capaz de alojar binario + Caddy + Mongo. Hetzner solo es competitivo si se usa con Atlas; con Mongo local el equivalente cuesta el doble. La RAM de Contabo tiene el costo de CPU compartida variable y fama desigual de E/S `[SECUNDARIO]`: para un servicio de baja carga es aceptable, pero se mide con un script de latencia de disco antes de dejarlo.

### 2.4 Base de datos

**MongoDB Atlas M0 (hoy «Free»)** [VERIFICADO mongodb.com/docs/atlas/reference/free-shared-limitations, 2026-11-20]:

| Dimensión | Límite verificado |
|---|---|
| Almacenamiento | **0.5 GB** (documentos sin comprimir + índices), fijo |
| Operaciones | **100 ops/s** (lecturas y escrituras); el exceso se encola y se limita con enfriamiento de 1 s por conexión |
| Conexiones | **500** |
| Transferencia | 10 GB de entrada y 10 GB de salida por **periodo móvil de 7 días** |
| Pausa por inactividad | **30 días** sin conexiones (una fuente secundaria decía 60: manda la página oficial) |
| Copias de seguridad | Solo **vista previa privada** (snapshot diario, hasta 4); `mongodump` sin `--oplog` ni usuarios y roles |
| Réplica | 3 nodos fijos, no configurable; MongoDB 8.0 |
| Regiones | «Un subconjunto» de AWS, Google Cloud y Azure (la lista no está en la página) |
| Otros | 1 clúster por proyecto; 100 bases y 500 colecciones; 32 MB de ordenación en memoria; sin auditoría, sin claves propias, sin peering ni endpoints privados; `allowDiskUse` ignorado; consultas limitadas al 100 % de tiempo en 5 min |
| Transacciones | La página **no las menciona**; la lista de comandos no soportados no incluye `startTransaction` ni `commitTransaction` [VERIFICADO mongodb.com/docs/atlas/unsupported-commands, 2026-11-20, lectura parcial], pero la compatibilidad de transacciones y de índices TTL en M0 **no está confirmada**: probar antes de depender (`[ESTIMACIÓN]`: debería funcionar por ser un replica set de 3 nodos) |

**Atlas Flex:** USD 0.011/h base = **USD 8/mes** (0-100 ops/s) hasta USD 30 (400-500 ops/s); 5 GB; sin cargo de salida; copias y regiones **no indicadas** en la página de precios [VERIFICADO mongodb.com/pricing, 2026-11-20]. Dedicado desde USD 56.94/mes.

**Alternativas de Mongo gratuito:** no se verificó ninguna oferta gratuita y permanente de otro proveedor con transacciones (por ejemplo DocumentDB, CosmosDB for MongoDB o Mongo de terceros) `[no verificado]`; ninguna reemplaza a M0 sin riesgo añadido. Se descartan por no poder confirmar fuente, límites ni compatibilidad.

**Mongo propio en el VPS:** replica set de un nodo (como ya pide el contrato), `mongod --replSet` con `bindIp 127.0.0.1`, copias `mongodump --oplog --gzip` cifradas con restic hacia almacenamiento externo, restauración ensayada (CT-RS-1/2). Costo: el VPS (≥ 2 GB) + almacenamiento externo de copias (Backblaze B2 y R2 tienen capas gratis o de centavos por GB `[SECUNDARIO, no verificado]`; el doc 10 §3.1 cita Storage Box BX11 de Hetzner ≈ EUR 3.2/mes por 1 TB, innecesario para decenas de MB). Riesgo: operar Mongo (actualizaciones, disco lleno, restauración), que Atlas gratuito no elimina porque sin copias tampoco protege.

**¿Conviene SQLite o PostgreSQL gratuito para este servicio?** Solo informar (el contrato usa Mongo y 29 `$jsonSchema`; nada se decide aquí):

| Almacén | Costo-beneficio | Qué cambiaría en el diseño hexagonal |
|---|---|---|
| **SQLite en el mismo VPS** (archivo, `WAL`, Litestream o `sqlite3 .backup` a almacenamiento externo) | Cero operación de servidor de base, RAM mínima (el VPS de USD 4 con 512 MB-1 GB bastaría), transacciones ACID simples, una sola máquina. Contras: un solo escritor, **sin réplica**, sin TTL nativo (lo haría un trabajador), restauración manual | Un nuevo adaptador de los puertos de repositorio; reescribir las 29 colecciones como tablas con JSON; reemplazar `$jsonSchema`, TTL, `findOneAndUpdate` condicional y transacciones por SQL; el dominio puro (crate de licencias, derechos `f(estado)`) **no cambia** |
| **PostgreSQL gratis** (Neon, Supabase u otros) | Transacciones y SQL completos; pero las capas gratuitas pausan o expiran (Render lo caduca a 30 días, Koyeb limita a 5 h activas) y no hay lectura oficial de los demás en esta sesión `[no verificado]` | Igual que SQLite más pool de conexiones y migraciones |

Ahorro real: en el VPS de USD 4.54 el costo no baja; solo se evitaría subir a ≥ 2 GB para Mongo (diferencia ≈ USD 0-5). **No compensa reescribir en Fase A** mientras el contrato y los esquemas estén escritos para Mongo; es una puerta de salida si Mongo local se vuelve un lastre. Los puertos del hexágono (repositorios, ledger, cola de trabajos) permiten el cambio sin tocar dominio.

## 3. Arquitecturas candidatas

### 3.1 A) Todo gratis

```mermaid
flowchart LR
  U[Usuario / app] -->|HTTPS| CF[Cloudflare Pages<br/>landing + legales]
  U -->|HTTPS api.| OCI[Oracle Always Free A1<br/>binario axum + Caddy]
  STR[Stripe webhooks] -->|HTTPS| OCI
  OCI -->|TLS 27017| M0[(Atlas M0<br/>512 MB, 100 ops/s)]
  OCI -->|HTTPS| RS[Resend]
  UP[Monitor externo gratis] --> OCI
```

Costo: dominio ≈ USD 0.93/mes (USD 11.17/año) y nada más. Pros: costo mínimo. Contras: sin copias en M0; Oracle puede reclamar una VM «ociosa», recortó el A1 y puede no tener capacidad; M0 y Oracle en regiones distintas añaden latencia por consulta (con transacciones que son varios viajes); sin SLA; un solo proveedor mal apoyado en soporte. Útil como **staging y respaldo frío**, no como producción de cobro.

### 3.2 B) Un solo VPS (binario + Mongo + Caddy + landing servida por el binario)

```mermaid
flowchart LR
  U[Usuario / app] -->|HTTPS| V
  STR[Stripe] -->|HTTPS| V
  subgraph V[VPS 2-4 GB]
    C[Caddy TLS automático] --> B[binario axum<br/>+ landing estática]
    B --> M[(Mongo replica set 1 nodo)]
  end
  B -->|HTTPS| RS[Resend]
  M -.copia cifrada diaria.-> BK[(Almacenamiento externo<br/>restic)]
  UP[Monitor externo] --> V
```

Costo ≈ USD 4.54-6.3 de VPS + 0.93 de dominio ≈ **USD 5.5-7.3/mes**. Pros: un solo lugar, TLS con Caddy sin costo, latencia mínima a Mongo, simple de operar. Contras: la landing cae con la API (Stripe y usuarios ven el sitio caído); sin WAF ni CDN; un único punto de fallo.

### 3.3 C) Híbrido: Cloudflare (Pages + DNS + WAF) + VPS mínimo + base

```mermaid
flowchart LR
  U[Usuario / app] -->|HTTPS| CFE[Cloudflare edge<br/>DNS, WAF, rate limiting, Turnstile]
  CFE --> PG[Pages: landing y legales]
  CFE -->|proxy api.| CAD[Caddy en VPS]
  STR[Stripe] -->|regla de excepcion /v1/webhooks/stripe| CAD
  subgraph V[VPS minimo]
    CAD --> B[binario axum]
    B --> M[(Mongo local o Atlas)]
  end
  B -->|HTTPS| RS[Resend]
  M -.copia cifrada.-> BK[(Almacenamiento externo)]
  CF2[Email Routing gratis] -.contacto@.-> BUZ[Buzon del dueño]
```

Variantes de costo:

| Variante | VPS | Base | Total mensual (con dominio USD 0.93) |
|---|---|---|---|
| **C-propio (recomendada)** | OVH VPS-1 USD 4.54 (4 GB) | Mongo local | **≈ USD 5.5** (+ copias externas ≈ 0-1) |
| C + Atlas M0 | Hetzner CPX02 EUR 5.49 ≈ USD 6.3 | M0 gratis (sin copias) | ≈ USD 7.2 |
| C + Atlas Flex | OVH o Hetzner CPX02 | Flex USD 8-30 | ≈ USD 13.5-37 |

Pros: la landing sigue arriba aunque el VPS caiga; WAF, rate limiting por IP y bloqueo a nivel borde sin costo; Turnstile (ya en el plan); DNS y TLS gestionados; buzón de contacto gratis. Contras: más piezas; **el WAF/proxy puede bloquear los webhooks de Stripe** (hay que excluir la ruta o permitir las IP de Stripe); la IP del cliente llega en `CF-Connecting-IP` y el binario solo debe confiar en ella si la conexión viene de rangos de Cloudflare (los contadores H-09 usan HMAC de IP) `[ESTIMACIÓN]`.

### 3.4 Comparación de fiabilidad, seguridad y mantenimiento

| Criterio | A todo gratis | B un VPS | C híbrido (C-propio) |
|---|---|---|---|
| Disponibilidad esperada de webhooks y licencias | Baja a media: reclamación de Oracle, capacidad, M0 en cola con 100 ops/s | Media: único host; reintentos de Stripe (3 días) y reconciliación cubren caídas cortas | Media a alta: igual que B, más landing y WAF con disponibilidad propia |
| Un caído impide validar premium | Sí; premium tolera hasta 35 d + 3 d gracia por el lease | Igual | Igual |
| TLS | Caddy con Let's Encrypt o certificado de origen | Caddy automático | Cloudflare Universal SSL en el borde + Caddy/origen (modo «Full strict») |
| Secretos | Variables de entorno en la VM (archivo `600`, fuera del repo); sin gestor | Igual; `systemd` con `EnvironmentFile` | Igual; los secretos de Cloudflare solo con token de alcance mínimo |
| Copias | **Sin copias fiables en M0** | restic cifrado a almacenamiento externo; probar restauración | Igual que B |
| WAF, límites, bloqueo de IP | Solo en la app | Solo en la app (y `ufw`, `fail2ban`) | Reglas de rate limiting y bloqueo en Cloudflare + la app |
| Mantenimiento | Bajo en la base, alto en Oracle (reclamación, capacidad) | Medio: SO, Mongo, certificados | Medio: lo de B + reglas del borde |
| Facilidad de migrar | Alta (Docker) | Alta | Alta |

### 3.5 Costo estimado a 100, 1.000 y 10.000 usuarios activos

Supuestos `[ESTIMACIÓN]`: 20-30 peticiones por usuario y día; ~5-10 operaciones de Mongo por petición; documentos de ~20-50 KB por usuario con ledger; correo con A2F en cada login (~20 correos por usuario y mes, doc 10 §4.3); conversión a pagantes 3-10 % (no se incluyen comisiones de Stripe, que ya están en `c`).

| Usuarios activos | Ops/s medias y de pico | Datos en Mongo | Correo | A) Todo gratis | B) Un VPS | C-propio |
|---|---|---|---|---|---|---|
| **100** | < 1 y ~10 | ~5 MB | Resend Free (al límite diario con A2F; Brevo de respaldo, gratis) | ≈ USD 0.9 | ≈ USD 5.5-6.5 | ≈ USD 5.5 |
| **1.000** | ~3 y ~30 | ~30-50 MB | Resend Free insuficiente (~180 usuarios con respaldo): SES ≈ USD 2-3 | ≈ USD 3-4 (M0 aguanta: < 100 ops/s de pico) | ≈ USD 8-10 | ≈ USD 7.5-9 |
| **10.000** | ~30 y ~100-300 | ~0.3-1 GB | SES ≈ USD 20 (200.000 correos) o Resend Pro USD 20 por 50.000 | **No aplica**: M0 se satura (100 ops/s y 0.5 GB); pasaría a Flex USD 8-30 | ≈ USD 30-40 (VPS de 8 GB ≈ USD 8-12 + correo) | ≈ USD 30-40 |

Con los números anteriores, el correo domina el costo a partir de 1.000 usuarios, no el hosting.

## 4. Punto de equilibrio frente al doc 18 §6.5

Costo variable por pagante `c ≈ USD 1.32` (doc 18 §6.5, sin cambios). Equilibrio `N* = ceil(F / c)` con el escenario base sin firma (DD-14) y sin contador:

| Arquitectura | F (USD/mes) | Equilibrio Fase A | Cambio frente al doc 18 (F = 7.2; N* = 6) |
|---|---|---|---|
| **Doc 18 §6.3 (referencia)** | 7.2 | 6 | n/a |
| A) todo gratis (solo dominio) | 0.93 | **1** | -5 |
| B) un VPS (OVH) | 5.5 | **5** | -1 |
| **C-propio (recomendada)** | 5.5 | **5** | -1 |
| C + Atlas M0 | 7.2 | 6 | 0 |
| C + Atlas Flex (USD 8) | 13.5 | 11 | +5 |
| B/C con Hetzner CPX12 (EUR 9.99 ≈ USD 11.5) | 12.4 | 10 | +4 |

Con contador opcional (USD 30): C-propio 35.5 → **27** pagantes (doc 18: 29). **Fase W** (VPS de IA ≈ USD 46 con el valor del doc 18 más Cloud): F = 53.2 − 7.2 + 5.5 = **51.5** → **40** pagantes (antes 41). Conclusión honesta: **cambiar de host ahorra de USD 0 a 6 al mes; no cambia de forma material el punto de equilibrio**, que sigue dominado por comisiones, reembolsos y el contador. El ahorro grande exige aceptar los riesgos de la arquitectura A.

## 5. Dominio ferimenty.com

### 5.1 Disponibilidad (consulta pública, sin registrar nada)

RDAP de Verisign (`rdap.verisign.com/com/v1/domain/ferimenty.com`) devolvió **HTTP 404** (no registrado), `rdap.org` también 404, `dig ferimenty.com` devolvió **NXDOMAIN** y `whois` no devolvió registro `[VERIFICADO consulta pública, 2026-11-20 noche, 2026-11-21 01:59 UTC]`. Un 404 de RDAP indica que no está registrado ahora, no que siga libre al intentar comprarlo ni que no esté en un periodo de reserva: **confirmar en la pantalla de compra del registrador**.

### 5.2 Registradores y precio de renovación (.com)

| Registrador | Renovación .com / año | Notas | Fuente |
|---|---|---|---|
| **Cloudflare Registrar** | ≈ USD 11.17 (al costo: «registro, transferencia y renovación siempre iguales o menores a lo que cobran registros e ICANN»); WHOIS privado y DNSSEC gratis; más de 430 TLD | La página no aclara si exige DNS de Cloudflare; fuentes secundarias dicen que sí. Verisign subió el mayorista de USD 10.26 a 10.97 el 1 de noviembre de 2026 | [VERIFICADO cloudflare.com/products/registrar, 2026-11-20] + [SECUNDARIO costgoat.com, nov 2026] |
| **Porkbun** | ≈ USD 11.81 (igual renovación y transferencia) | Instantánea de noviembre 2026 | [SECUNDARIO] |
| **Spaceship** | ≈ USD 10.18 | Instantánea del 24-oct, sin confirmar tras la subida de Verisign | [SECUNDARIO] |
| **Namecheap** | ≈ USD 18.5-20 en renovación (más tarifa ICANN USD 0.20) | Precio de entrada menor, renueva más caro | [SECUNDARIO] |
| **Squarespace Domains** (ex Google Domains) | ≈ USD 22 | Más caro del grupo | [SECUNDARIO] |

**Recomendación: Cloudflare Registrar** (precio mínimo estable, DNS, DNSSEC y Email Routing en un solo panel). Alternativa si se quisiera no concentrar todo en un proveedor: Porkbun y apuntar los NS a Cloudflare. Activar **2FA con llave o TOTP**, bloqueo de transferencia y renovación automática con aviso a un segundo correo; perder el dominio rompe licencias (el host de la API está compilado en la app, HANDOFF §3).

### 5.3 DNS y registros necesarios

| Registro | Valor / ejemplo | Para qué |
|---|---|---|
| `A` / `AAAA` de `api` | IP del VPS (proxy naranja o solo DNS) | API y webhooks |
| Apex `@` y `www` | `CNAME` (aplanado) hacia `<proyecto>.pages.dev` (Pages) o `A` al VPS en B; `www` redirige al apex o viceversa | Landing |
| `MX` del apex | Los que asigne Email Routing (recepción de `contacto@`, `soporte@`) | Correo entrante gratis |
| `TXT` SPF, `CNAME`/`TXT` DKIM, `MX` del subdominio de envío | Los que muestre Resend al añadir el dominio; Resend recomienda enviar desde un **subdominio** (por ejemplo `updates.` o `mail.`) [VERIFICADO resend.com/docs/dashboard/domains/introduction, 2026-11-20]; los nombres exactos de los registros no se leyeron: copiar los del panel | Entregabilidad de los códigos de acceso |
| `TXT _dmarc` | `v=DMARC1; p=none; rua=mailto:dmarc@ferimenty.com` al inicio; subir a `quarantine` tras revisar informes (Resend lo recomienda tras verificar) | Autenticación del dominio |
| `CAA` | `0 issue "letsencrypt.org"` y, si Cloudflare está delante, también las CA de Cloudflare (Let's Encrypt, Google Trust Services y SSL.com según `[SECUNDARIO]`) | Restringe quién emite certificados |
| **DNSSEC** | Activar en el registrador y publicar el registro `DS` (Cloudflare lo ofrece con un clic, verificado arriba) | Integridad de DNS |
| Verificación de Stripe | Un `TXT` si lo pidiera para el dominio del extracto | Alta de la cuenta |

Subdominios: `ferimenty.com` y `www` para el sitio; `api.ferimenty.com` para la API, como pide el OpenAPI. Mismo origen para todo es posible, pero el contrato ya fijó `api.` (ver §7.3).

**Correo entrante gratis:** Cloudflare Email Routing está disponible en planes gratis y de pago y reenvía a destinos verificados, además de admitir Workers [VERIFICADO developers.cloudflare.com/email-routing, 2026-11-20]; los límites por mensaje no se leyeron. Cubre `contacto@`, `soporte@` y `legal@` (Stripe exige contacto con correo directo, doc 21 §2.7). Responder desde la dirección del dominio requiere un servicio de envío aparte (Resend solo para transaccional; no usar listas masivas por el límite diario).

### 5.4 Pasos para que Stripe apruebe el sitio

Resumen del [doc 21 §2.7](21-pagos-latam-usa-y-fiscal.md), sin volver a leer Stripe: comprar el dominio (A0) → DNS y TLS → correo del dominio (Email Routing + Resend) → publicar el sitio con **descripción clara del producto, precios con moneda, correo de contacto directo, políticas de reembolso y de cancelación, privacidad, términos, dirección comercial, condiciones de promociones y HTTPS** [VERIFICADO docs.stripe.com/get-started/checklist/website, 2026-11-20 vía doc 21] → completar la cuenta Stripe México con alta fiscal → modo producción. **Implicación de hosting:** el sitio debe estar **estable y rastreable** cuando Stripe lo revise; la landing en Cloudflare Pages lo garantiza aunque el VPS esté en mantenimiento.

## 6. Recomendación por fase

### 6.1 Fase A (ahora): arquitectura C-propio

| Componente | Elección | Costo mensual |
|---|---|---|
| Dominio | `ferimenty.com` en Cloudflare Registrar | ≈ USD 0.93 |
| DNS, DNSSEC, WAF, rate limiting, Turnstile, Email Routing | Cloudflare gratis | 0 |
| Landing y legales | Cloudflare Pages | 0 |
| API, cuentas, webhooks | VPS **OVH VPS-1** (2 vCPU, 4 GB) con Caddy + binario + Mongo en replica set de un nodo; alternativas: Contabo Cloud VPS 4 (EUR 5.50) o Hetzner CPX12 (EUR 9.99) | USD 4.54 |
| Copias | `mongodump --oplog` + restic cifrado a almacenamiento externo; copia diaria de OVH de 24 h como segunda red | 0-1 |
| Correo | Resend Free (+ Brevo de respaldo; SES desde ~180 usuarios) | 0 |
| Monitoreo | Un monitor externo gratis (§6.4) | 0 |
| **Total** | | **≈ USD 5.5-6.5** |

Staging y desarrollo: **Atlas M0** (gratis) o el mismo VPS con otra base. **Oracle Always Free** solo como entorno de pruebas o destino adicional de copias, sin depender de él. Fly.io (USD 2.19-4.39/mes cubiertos por el crédito de USD 5 si el plan Free de la página oficial se mantiene) es una alternativa a vigilar para la API sola con Atlas, **no confirmada** por la contradicción de fuentes.

### 6.2 Cuándo migrar

| Disparador | Acción |
|---|---|
| ≥ ~180 usuarios activos o Resend al 80 % del tope diario | SES como primario (USD 0.10 por 1.000 correos, doc 10 §4.3) |
| Datos > 1 GB o CPU del VPS sostenida > 60 % o RAM > 75 % | VPS de 8 GB (Contabo Cloud VPS 6/8, ≈ EUR 7.5-14) o Atlas Flex |
| Se pierde un webhook (evento `fallido` > 24 h sin reconciliar) o la reconciliación nocturna encuentra divergencias repetidas | Segundo VPS de respaldo o proveedor con mejor SLA (Hetzner CPX12) |
| Se abre la **Fase W** (VPS de IA) | El VPS de IA se contrata aparte (doc 18 §6.8); Cloud se queda en su VPS pequeño; el costo fijo sube a ≈ USD 51.5 |
| Más de un administrador, auditoría o PCI interno | Atlas con respaldos y auditoría o Mongo en nodo dedicado |

### 6.3 Condiciones de «no usar free» para producción

No usar una capa gratuita para el servicio de cobro si se da cualquiera de estas:

1. **Duerme o escala a cero** (Render Free, Railway Free, Containers): rompe polling, reconciliación y primer intento de webhook.
2. **Sin disco persistente ni copias fiables** (Render Free, M0 sin backup): pierde datos monetarios.
3. **Un reclamo o cierre unilateral con poco aviso** puede borrar la VM (Oracle: reclamación por inactividad, recortes ya ocurridos; cuentas rechazadas).
4. **Se pierden eventos de Stripe**: si en modo de prueba o producción se registra un evento sin aplicar tras el ciclo de reintentos, o la reconciliación nocturna corrige derechos con frecuencia.
5. **Más de 100 ops/s o más de 0.4 GB** en Atlas M0, o la primera vez que `/readyz` falle por transacciones.
6. Términos que **prohíben uso comercial** (GitHub Pages, Vercel Hobby `[SECUNDARIO]`).

### 6.4 Plan de contingencia si la capa gratuita se cierra

- **Cloudflare Pages se encarece o cambia:** la landing son archivos estáticos: pasar a servirla desde el binario con Caddy (arquitectura B) en minutos; sin cambios de código.
- **Atlas M0 cambia, se pausa o se cierra:** se usa solo en staging; producción ya está en Mongo local (sin dependencia).
- **Oracle reclama o recorta:** no es parte de producción.
- **El VPS de OVH sube de precio o falla:** imagen Docker portable y restauración ensayada de restic en cualquier VPS de ≥ 2 GB (Contabo, Hetzner, Netcup, DigitalOcean); el procedimiento y el RTO de 2 h del HANDOFF X3 mandan; DNS con TTL corto (300 s) para cambiar la IP.
- **Cloudflare cae o suspende la cuenta:** el DNS puede delegarse a otro proveedor de DNS desde el registrador; mantener una copia exportada de la zona.

### 6.5 Checklist de despliegue (Fase A)

- [ ] Dominio comprado con 2FA, bloqueo de transferencia y renovación automática; zona DNS exportada.
- [ ] DNSSEC activo (`DS` publicado), CAA, SPF, DKIM, DMARC (`p=none` y luego `quarantine`) verificados en el panel de Resend.
- [ ] TLS: Caddy con certificado automático; Cloudflare en «Full (strict)»; **TLS 1.2 o superior** en la entrada (Stripe solo habla 1.2 y 1.3).
- [ ] Regla del WAF que **permite** `POST /v1/webhooks/stripe` (sin desafío de bots ni reescritura del cuerpo: la firma se verifica sobre el cuerpo en bruto) y que limita el resto por IP.
- [ ] Variables de entorno en `EnvironmentFile` con permisos `600`: secreto de firma de webhooks de Stripe (con rotación de hasta 7 días de convivencia), clave de API de Stripe, clave de Resend, claves de servicio de licencias, `MONGODB_URI`. Nada en el repositorio.
- [ ] `ufw` con 22 (solo por llave, con `fail2ban`), 80 y 443; Mongo en `127.0.0.1` con autenticación; actualizaciones de seguridad automáticas.
- [ ] Mongo en replica set de un nodo; `/readyz` devuelve 503 sin transacciones; índices TTL creados.
- [ ] Copias nocturnas cifradas fuera del host, **restauración ensayada** con RPO 24 h y RTO 2 h medidos (CT-RS-1, CT-RS-2) antes de abrir cobro.
- [ ] Monitoreo externo gratuito de `https://api.ferimenty.com/healthz` y de la landing cada 3-5 minutos (UptimeRobot Free: 50 monitores a 5 min, pero su uso comercial está en disputa entre fuentes; Better Stack Free: 10 monitores a 3 min, apto para proyectos comerciales según fuentes; ambos `[SECUNDARIO]`) + un *heartbeat* de la reconciliación nocturna con Healthchecks.io (plan gratuito de 20 comprobaciones `[SECUNDARIO]`) con aviso por correo.
- [ ] Alertas: evento de Stripe `fallido`, error 5xx sostenido, disco > 80 %, memoria > 85 %, certificado a < 14 días, fallo de copia, límite diario de correo > 80 %.
- [ ] Stripe: endpoint de producción distinto del de prueba; reenvío manual probado con la CLI; una prueba que mate el proceso tras guardar el evento (CT-WH).
- [ ] Presupuesto: alerta de gasto en el VPS y cuenta de Cloudflare sin plan de pago activo salvo lo previsto.

## 7. Qué no está verificado y decisiones abiertas

1. **No verificado:** transacciones y TTL en Atlas M0 (la documentación no las menciona; probar); regiones de M0 y de Flex; copias de Flex; IVA que cobra cada proveedor a un cliente de México; ubicaciones de OVH VPS-1; precio exacto de Contabo Cloud VPS 4 (la página muestra dos importes); términos comerciales de Netlify; Hobby de Vercel y UptimeRobot; límites de Email Routing; si Pay As You Go de Oracle exime de la reclamación o de la falta de capacidad (la FAQ oficial no se pudo leer: 403); fecha exacta del recorte de Oracle A1 de 4 a 2 OCPU; si el plan Free de Fly.io de USD 5 aplica a cuentas nuevas (la página oficial y las reseñas se contradicen); si el driver de Mongo para Rust compila para Workers (`[ESTIMACIÓN]`: no).
2. **Medir al compilar:** RAM real del binario con Mongo y Caddy, latencia a Mongo y E/S del VPS elegido; hasta entonces las cifras de §3.5 son estimaciones.
3. **Decisión de diseño para el dueño y X1/W1 (no resuelta aquí):** con la landing en Pages y la API en `api.`, el contrato fija una cookie `__Host-fsid` (solo del host que la emite). Las páginas de **login, consentimiento de vinculación y código de dispositivo** (con CSP estricta, HANDOFF W1/W3) deben vivir en el mismo host que emite la cookie o la API debe aceptar CORS con credenciales entre `ferimenty.com` y `api.ferimenty.com` (mismo sitio). La opción más simple y barata: **esas páginas las sirve el binario en `api.`/`cuenta.`; Pages solo sirve la landing y los legales**. Documentarlo antes de que W1 empiece.
4. **Corrección sugerida al HANDOFF §5:** «El servidor de X1/C6 es en Node» contradice la decisión del dueño (Rust con axum).

## 8. Fuentes y fechas

Oficiales leídas el 2026-11-20: docs.oracle.com/en-us/iaas/Content/FreeTier/resourceref.htm; mongodb.com/docs/atlas/reference/free-shared-limitations; mongodb.com/docs/atlas/unsupported-commands (lectura parcial); mongodb.com/pricing; developers.cloudflare.com (pages/platform/limits, workers/platform/limits, workers/runtime-apis/tcp-sockets, containers/pricing, email-routing); cloudflare.com/products/registrar; docs.cloud.google.com/free/docs/free-cloud-features; aws.amazon.com/free; fly.io/pricing.md; railway.com/pricing; render.com/docs/free; koyeb.com/pricing y /docs/faqs/pricing; deno.com/deploy/pricing; docs.github.com (límites de Pages); netlify.com/pricing; vercel.com/docs/limits/fair-use-guidelines; hetzner.com/cloud y /cloud/regular-performance; netcup.com/en/server/vps; contabo.com/en/vps; ovhcloud.com/en/vps; digitalocean.com/pricing/droplets; docs.stripe.com/webhooks; resend.com/docs/dashboard/domains/introduction; rdap.verisign.com (consulta pública).

Secundarias (resultados de buscador y comparadores, 2026): reseñas de Oracle Always Free (cloudpicked, inithtml, site2us, klymentiev, draft-publish, unixgaming) sobre el recorte y las altas; reseñas de Hetzner (bitdoze, betterstack, northflank, webhosting.today) sobre las subidas de abril y junio de 2026; comparadores de dominios (costgoat, etemora, choosebetter.tools) con precios de noviembre de 2026; comparadores de VPS (liquidweb, zoomnod, virtarix) para Hostinger; comparadores de monitoreo (betterstack, productcompass, uptimerobot). Todos pendientes de confirmar en la página oficial al contratar.
