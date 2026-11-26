# 06 - Plan de seguridad de Ferimenty

Estado: borrador de fase 2. Alcance: web pública con login (contraseña + código por correo), backend Rust, módulo IA y workers IA (pull, contenedores del mismo VPS), MongoDB, renderizador Chromium headless, voz clonada, correo por API HTTPS, vista admin invisible, uso "sin límite", todo en Docker sobre **un solo VPS** y con **toda comunicación cifrada (TLS público + mTLS interno con CA propia)**.

Este plan *apoya* el cumplimiento (GDPR, etc.); la validación formal corresponde a un especialista o auditor. Los controles se describen por capacidad; las referencias a Rust, Mongo, Caddy/Traefik o Chromium salen de las decisiones ya tomadas en `README.md`, `03` y `02`.

Leyenda de prioridad: **Crítica / Alta / Media / Baja**. Etiqueta de fase: **[MVP]** obligatorio antes de abrir al público; **[Post]** después del MVP, con disparador. Estados del checklist: `[ ]` pendiente, `[~]` en progreso, `[x]` hecho y verificado (solo con evidencia), `[!]` bloqueado, `[-]` diferido o no aplica.

---

## 1. Resumen ejecutivo

1. Las tres superficies de mayor riesgo son: (a) el HTML/CSS/SVG generado por el LLM y renderizado en Chromium (código no confiable, influido por el guion del usuario), (b) el canal app <-> workers IA (hoy contenedores del mismo VPS; el contrato pull con mTLS está pensado para que un worker pueda ir algún día a otro host sin bajar el nivel de seguridad), y (c) la cuenta admin, cuya existencia no debe ser detectable.
2. El diseño de red ya ayuda: un solo punto expuesto (proxy), workers que solo hacen conexiones salientes, render sin red, **y ningún enlace en claro**: el tramo público usa Let's Encrypt y todo el tráfico interno usa mTLS obligatorio con una CA interna propia (sección 4.18, controles TLS-xx). El plan convierte esas decisiones en controles verificables.
3. El abuso económico ("sin límite") es una amenaza de seguridad, no solo de capacidad: cuotas blandas, cola justa y límites por cuenta e IP son obligatorios desde el MVP.
4. Los datos personales son mínimos (correo y nombre de usuario), pero la **muestra de voz** es un dato biométrico potencial y un vector de deepfake: tratarla como dato sensible.
5. Obligatorio para el MVP: **TLS/mTLS en todos los enlaces con CA interna**, autenticación robusta (contraseña Argon2id + código de un solo uso por correo para todos), rol admin uniforme (mismo login, factor extra invisible), autorización por recurso, sandbox del renderizador, autenticación de workers, proxy endurecido, Docker endurecido, secretos fuera del código, cuotas, logs sin datos sensibles, backups y CI con auditoría de dependencias, **puerta de edad 18+ (EDAD), canal de denuncias y moderación mínima (MOD) y marca de contenido sintético en audio y video (SIN)**.

---

## 2. Contexto, supuestos y desconocidos

**Contexto conocido**
- Datos del usuario: correo, nombre de usuario, guiones, MP4/PNG generados, muestra de voz (~30 s) para clonación.
- Único punto expuesto: reverse proxy (TLS público por ACME, rate limiting, filtrado). Contenedores: `proxy`, `pki`, `front`, `back`, `mongo`, `ai-orchestrator`, `llm`, `tts`, `render` (doc 03 §5, doc 04 §8), todos en un solo VPS.
- Los workers IA (contenedores) hacen pull por mTLS: `claim`, `heartbeat`, `complete` (doc 03 §8.2). Ese contrato se conserva para poder escalar a otro host algún día.
- Toda comunicación va cifrada: cliente -> proxy (TLS público), proxy -> back/front, back <-> workers, workers -> llm y back -> Mongo (mTLS/TLS con CA interna), back -> API de correo y cualquier almacenamiento externo (HTTPS verificado).
- El LLM produce HTML/CSS/SVG; Chromium captura PNG; el contrato de captura prohíbe `<script>` y red (doc 02 §3).
- Vista admin solo para credenciales de admin, sin rastro visible.

**Supuestos** (corregir si no son ciertos)
- Equipo pequeño (1-3 personas), un solo VPS de producción; la Mac del dueño solo se usa para desarrollo y pruebas.
- Correo transaccional por una API HTTPS: recomendación del doc 10 §4.5 (Resend primario + Brevo o SES de respaldo; confirmar precios y límites); en el código, un puerto `Mailer` con adaptadores intercambiables.
- No hay pagos en el MVP (sin PCI-DSS). Hay usuarios en la UE (GDPR aplica).
- Registro abierto con verificación de correo.
- Los admins son pocos (1-3), creados fuera de banda.

**Desconocidos** (ver preguntas finales, sección 14)
- Proveedor de VPS y de correo (API HTTPS), política de retención exacta, si habrá cuentas de pago, si algún día los workers estarán en otro host y de quién.

---

## 3. Modelo de amenazas

### 3.1 Activos

| Activo | Valor | Impacto si se compromete |
|---|---|---|
| Cuentas (correo, usuario, hash) | Alto | Suplantación, spam, fuga de datos personales |
| Cuenta/credenciales admin | Crítico | Control de usuarios, cola, datos y configuración |
| Muestras de voz y voces clonadas | Alto | Deepfake, suplantación, daño reputacional y legal |
| Guiones y videos de usuarios | Medio | Privacidad, propiedad |
| Secretos (tokens de worker, clave de la API de correo, claves de firma y de HMAC de códigos, BD) | Crítico | Salto lateral, suplantación del sistema |
| CA interna (clave de la intermedia, raíz offline) | Crítico | Emitir identidades falsas de cualquier servicio; descifrar o suplantar el tráfico interno |
| Capacidad de cómputo (CPU/GPU, cola) | Medio | Costos, denegación de servicio |
| Reputación del dominio de correo | Medio | Correos a spam, bloqueo del dominio |
| Workers IA (contenedores) | Alto | Lectura de jobs ajenos, pivote hacia otros contenedores |

### 3.2 Actores de amenaza

Bot de registro masivo; usuario malicioso con cuenta legítima (prompt injection, subida hostil, abuso de cuota); atacante externo sin cuenta (fuerza bruta, enumeración, escaneo); atacante que busca el rol admin; worker comprometido o suplantado; dependencia o imagen comprometida (cadena de suministro); error interno (secreto en repo, backup sin cifrar).

### 3.3 Zonas de confianza

```mermaid
flowchart LR
    subgraph Z0[Z0 Internet - no confiable]
        U[Usuarios / bots / atacantes]
    end

    subgraph Z1[Z1 Perimetro - VPS]
        RP[proxy: TLS publico ACME, HSTS, rate limit,<br/>limites de body, filtrado, mTLS hacia dentro]
    end

    subgraph ZP[ZP PKI - interna]
        CA[pki: CA interna intermedia<br/>raiz offline fuera del VPS]
    end

    subgraph Z2[Z2 Aplicacion - red interna VPS, solo mTLS]
        FE[front estatico]
        BE[back Rust: auth, sesiones,<br/>autorizacion, cola, validacion]
        MAIL[(cliente HTTPS a la API de correo)]
    end

    subgraph Z3[Z3 Datos - red interna sin salida]
        DB[(MongoDB requireTLS)]
        ST[(Almacen MP4 / PNG / voz)]
    end

    subgraph Z4[Z4 Computo IA - semi-confiable, contenedores del VPS]
        W[ai-orchestrator / worker<br/>solo conexion saliente]
        LLM[llm llama-server tras sidecar mTLS]
        TTS[tts + muestra de voz]
    end

    subgraph Z5[Z5 Sandbox - NO confiable]
        R[render: Chromium headless + ffmpeg<br/>sin red, solo lectura, sin privilegios]
    end

    U -->|HTTPS Lets Encrypt| RP
    RP -->|mTLS| FE
    RP -->|mTLS| BE
    BE <-->|TLS + cert cliente| DB
    BE <--> ST
    BE -->|HTTPS verificado| MAIL
    W -. saliente mTLS + token + firma .-> BE
    W -->|mTLS| LLM
    W --> TTS
    W -->|HTML validado, por stdin/volumen efimero| R
    R -->|solo PNG| W
    CA -. emite certificados de corta vida .-> RP
    CA -.-> BE
    CA -.-> W
    CA -.-> DB
```

Fronteras de confianza clave: Z0->Z1 (todo es hostil; único tramo con certificado público); toda arista interna exige mTLS con certificados de la CA interna (ZP) y autoriza por identidad; Z4->Z2 (el worker **no** es de confianza: el `back` valida cada resultado); Z4->Z5 (el HTML generado por el LLM es código no confiable); Z5->Z4 (solo se acepta un PNG con cabecera, tamaño y dimensiones verificadas).

### 3.4 STRIDE por componente

S = suplantación, T = manipulación, R = repudio, I = divulgación de información, D = denegación de servicio, E = elevación de privilegios.

| Componente | Amenazas principales | Controles (IDs) |
|---|---|---|
| **Proxy** | S: IP falsa vía cabeceras `X-Forwarded-For` en cliente; T: request smuggling; D: slowloris, cuerpos enormes, inundación; I: versiones y errores en cabeceras; S: certificado público mal emitido o caducado | PRX-01..PRX-06, TLS-07 |
| **Front estático** | T/E: XSS DOM, inclusión de scripts de terceros; I: mapas de código o rutas admin en el bundle | PRX-03, ADM-06, VAL-06 |
| **Back (API)** | S: fuerza bruta, credential stuffing, enumeración; T: inyección NoSQL, mass assignment; R: acciones sin traza; I: IDOR, errores verbosos; D: endpoints costosos; E: admin por claim manipulado, IDOR vertical | AUT-*, ADM-*, AZ-*, VAL-*, CUO-*, LOG-* |
| **Sesiones/tokens** | S: robo de cookie, fijación; E: claim de admin falsificado | AUT-03, AUT-04, ADM-04 |
| **Código de acceso y verificación por correo (API HTTPS)** | S: suplantación de dominio (SPF/DKIM/DMARC), código o enlace adivinable, fuerza bruta del código de 6-8 dígitos, interceptación del correo; D: usar el servicio para enviar spam a terceros (relay); I: enumeración por "correo ya existe", fuga de códigos en logs o en el proveedor | AUT-05, AUT-08, AUT-09, COR-01..COR-07 |
| **Subida de voz** | T: archivo malicioso (polyglot, decompresión bomba); I: voz de terceros sin consentimiento; D: archivos enormes; E: parsers explotables | VOZ-01..VOZ-06 |
| **Cola y planificador** | T: encolar trabajos de otro usuario; D: acaparar cola; R: sin traza de quién encoló | AZ-01, CUO-01..CUO-04 |
| **Canal app <-> worker (pull)** | S: worker falso reclama jobs y roba guiones y voces; T: resultados falsificados; replay de `complete`; E: worker lee jobs de cualquiera; I: sniffing en la red Docker si hubiera enlaces en claro | IPC-01..IPC-06, TLS-01..TLS-04 |
| **CA interna y certificados** | S/E: robo de la clave de la intermedia = emitir cualquier identidad; certificado de servicio filtrado; T: desactivar la verificación (`skip_verify`) "para depurar"; D: caducidad de certificados que tumba todo | TLS-02..TLS-08 |
| **Módulo IA / LLM** | T: prompt injection desde guion o muestra; I: fuga del prompt de sistema o de datos de otros usuarios en el contexto; D: prompts de coste extremo | PI-01..PI-06 |
| **Renderizador Chromium** | E: escape de sandbox, XSS con JS; I: lectura de `file://`, SSRF a metadatos o red interna, exfiltración vía recursos externos (`<img src>`, `@import`, `url()`, `<link>`); D: bucles, memoria; T: PNG con contenido ofensivo | REN-01..REN-10 |
| **TTS / voz clonada** | Abuso deepfake, voces de famosos, uso sin consentimiento | VOZ-01..VOZ-06 |
| **MongoDB** | I: acceso sin auth, puerto expuesto, conexión sin TLS; T: inyección de operadores (`$ne`, `$where`); I: backups en claro | DAT-01..DAT-04, VAL-03, TLS-01, TLS-09 |
| **Almacén de medios** | I: URL predecible, path traversal en `proyecto_id`; E: acceso a MP4 ajeno | AZ-02, AZ-03 |
| **Contenedores Docker/VPS** | E: escape de contenedor, socket Docker montado, contenedor root; I: secretos en variables visibles; D: sin límites de recursos | DOC-01..DOC-09 |
| **Workers IA (contenedores)** | I/E: contenedor comprometido que lee jobs o salta a otros contenedores; D: caídas por OOM; S: token o certificado de worker robado | IPC-04, IPC-06, DOC-02, DOC-03, TLS-03 |
| **CI/CD y dependencias** | T: dependencia o imagen comprometida; I: secretos en el repo | SDL-01..SDL-06 |
| **Cuenta admin / vista admin** | I: descubrimiento de la existencia del rol; S/E: ataque dirigido a la cuenta admin | ADM-01..ADM-10 |

---

## 4. Controles seleccionados

Cada control tiene ID, fase, prioridad y **criterio de verificación**. Los mismos IDs se usan en el checklist final (sección 11).

### 4.1 Autenticación y cuentas (AUT)

| ID | Control | Fase | Prior. | Verificación |
|---|---|---|---|---|
| AUT-01 | Hash de contraseñas con **Argon2id** (parámetros según memoria disponible del VPS, p. ej. >= 19 MiB, t=2, p=1 como mínimo OWASP; calibrar a ~100-250 ms por verificación), sal única por contraseña, parámetros versionados en el hash para poder rehacer. Rehash automático al subir parámetros | MVP | Crítica | Test: dos contraseñas iguales dan hashes distintos; el formato PHC lleva `argon2id`; no existe ningún campo con la contraseña en claro en BD ni en logs |
| AUT-02 | Política de contraseña: mínimo 10-12 caracteres, sin reglas de composición absurdas, máximo alto (>= 128) para evitar DoS por hash, comprobación contra lista de contraseñas filtradas (offline o k-anonimato) | MVP | Alta | Test de alta con contraseña de la lista de filtradas: rechazada |
| AUT-03 | Sesiones: token opaco aleatorio de >= 128 bits guardado **hasheado** en servidor (revocable), cookie `HttpOnly; Secure; SameSite=Lax` (o `Strict`), prefijo `__Host-`, caducidad absoluta de **14 días** e inactividad de **24 h** para usuarios (decisión unificada con 05 §3.3; admin más corta, ADM-09: 8 h absolutas y 60 min de inactividad), renovación del identificador al iniciar sesión (anti-fijación) y al cambiar privilegios | MVP | Crítica | Inspección de cookie en el navegador; test de fijación; revocar sesión en BD invalida la siguiente petición |
| AUT-04 | Cerrar sesión revoca en servidor; "cerrar todas las sesiones" y revocación automática al cambiar contraseña o correo | MVP | Alta | Test: token viejo devuelve 401 tras cambio de contraseña |
| AUT-05 | **Verificación de correo** al registrarse (distinta del código de cada login, AUT-09): token de un solo uso, >= 128 bits, hasheado en BD, caduca (p. ej. 24 h), atado a la cuenta; sin sesión plena hasta verificar; reenvío limitado | MVP | Alta | Test: token reutilizado o caducado falla; no se puede encolar jobs con correo sin verificar |
| AUT-06 | **Anti-enumeración**: registro, login (pasos 1 y 2), recuperación y reenvío responden **igual** exista o no la cuenta ("Si el correo es válido, recibirás un mensaje"); misma forma de respuesta, mismo código HTTP y **tiempos similares** (ejecutar un hash ficticio cuando el usuario no existe; encolar el envío de correo de forma asíncrona para no filtrar por latencia). Nombre de usuario: comprobar disponibilidad solo tras tener sesión o con rate limit estricto | MVP | Alta | Prueba diferencial: respuestas y distribución de tiempos indistinguibles entre usuario existente, inexistente y bloqueado (p. ej. 1000 muestras, diferencia de medias dentro del ruido) **[C1, contrato provisional]** Precedencia (H-09): el límite de **red** por HMAC de IP se evalúa antes de consultar cuentas y es el único que produce `429 + Retry-After`; cuenta inexistente, bloqueada o límites por cuenta/par no cambian estado, cuerpo, cabeceras ni latencia. |
| AUT-07 | **Bloqueo progresivo**: contador por cuenta **y** por IP **y** por par (cuenta, IP); retardo exponencial o CAPTCHA tras N fallos; sin bloqueo duro permanente (evita que un atacante bloquee a la víctima). El bloqueo no cambia la respuesta visible (misma respuesta genérica) | MVP | Alta | Test: 10 fallos seguidos activan retardo; la víctima legítima puede entrar tras verificar por correo; respuesta idéntica **[C1, contrato provisional]** Los límites por cuenta son silenciosos; los contadores viven en `senales_tmp` y sobreviven a reinicios. |
| AUT-08 | Recuperación de contraseña con token de un solo uso y corta vida; aviso por correo al cambiar contraseña, correo o activar/desactivar A2F | MVP | Alta | Test de reutilización y caducidad; correo de aviso recibido |
| AUT-09 | **A2F por código de un solo uso enviado al correo, para TODOS los usuarios y con exactamente el mismo flujo**. Paso 1: `POST /auth/login {correo, contrasena}` (Argon2id, AUT-01) devuelve **siempre** el mismo cuerpo con un `desafio_id` opaco, también si el correo no existe, está bloqueado o la contraseña es errónea (en esos casos no se envía correo y el paso 2 fallará igual que un código incorrecto). Paso 2: `POST /auth/login/verify {desafio_id, codigo}`. El código: 8 dígitos de CSPRNG, guardado como **HMAC-SHA-256 con clave de servidor** (no hash simple: entropía baja), de un solo uso, caduca a los 10 min, atado al `desafio_id`, a la cuenta y al navegador, **máx. 5 intentos** por desafío (luego se invalida), reenvío con espera de 60 s y máx. 5/hora por cuenta (el nuevo código invalida el anterior), sin "recordar dispositivo" en el MVP, nunca en logs ni en respuestas. El correo lleva solo el código y el aviso "si no fuiste tú", sin enlace de acceso directo. La sesión plena solo se emite tras el paso 2. Limitación honesta: el correo es un segundo factor tan fuerte como el buzón del usuario; se recomienda al usuario proteger su correo y el admin lleva un factor extra (ADM-05) | MVP | Crítica | Test: contraseña correcta sin código no abre sesión; código reutilizado, caducado o de otro desafío falla; el 6.º intento falla aunque el código sea correcto; respuestas del paso 1 y 2 indistinguibles entre cuenta existente e inexistente; el código no aparece en logs ni en el proveedor de correo más allá del propio mensaje **[C1, contrato provisional]** El cambio de contraseña, correo o A2F revoca todas las sesiones web y todos los vínculos de la app. El correo es un desafío de acceso, sin atribuirle garantía AAL2. |
| AUT-13 | **Factor adicional voluntario** (TOTP o WebAuthn) para usuarios que lo quieran, además del código por correo (nunca en lugar de él); códigos de recuperación hasheados; secretos TOTP cifrados en reposo; no modifica nada visible del login de quienes no lo activan ni delata al admin | Post | Media | Alta y baja del factor; código de recuperación de un solo uso. Disparador: incidentes de toma de cuenta, planes de pago o peticiones de usuarios |
| AUT-10 | Detección de credential stuffing: alertar picos de fallos distribuidos (muchos usuarios, pocas IP o al revés) | Post | Media | Alerta de prueba disparada con tráfico simulado |
| AUT-11 | CSRF: cookies `SameSite`, token anti-CSRF o cabecera personalizada obligatoria en peticiones que cambian estado, comprobación de `Origin` | MVP | Alta | Petición cross-site sin token rechazada |
| AUT-12 | CORS: ninguno por defecto (mismo origen); si hace falta, lista explícita sin comodín | MVP | Media | Petición con `Origin` ajeno sin cabeceras CORS |

### 4.2 Rol admin sin delatarlo (ADM)

Objetivo: que desde fuera sea imposible distinguir "esto es un admin" de "esto es un usuario normal", incluso para alguien que conozca la contraseña correcta de un usuario normal o intente adivinar rutas.

**Diseño**

1. **Un solo endpoint de login** (el mismo `POST /api/v1/auth/login` para todos) y **una sola pantalla de login**. No hay `/admin`, `/admin/login`, `/dashboard-admin`, ni botón o enlace oculto en el HTML, JS, `robots.txt`, `sitemap.xml`, mapas de código o comentarios.
2. **Respuesta uniforme**: la respuesta de login es la misma estructura para admin y usuario (mismos campos, mismo tamaño aproximado, mismas cabeceras). No se devuelve `role`, `isAdmin`, `permissions` ni nada equivalente en el cuerpo de login.
3. **Tiempos constantes**: misma ruta de código y mismo costo (un solo hash Argon2id por intento, hash ficticio si el usuario no existe), sin ramas por rol antes de autenticar; padding de tiempo hasta un mínimo fijo si hace falta.
4. **Claims en la sesión del servidor, no en el cliente**: el rol vive en el registro de sesión del servidor (o en un token firmado que el cliente no interpreta ni necesita leer). El cliente nunca decide su rol. Cada petición recalcula la autorización desde el servidor.
5. **Mismo login y mismo segundo paso para todos**: todos los usuarios, admin incluido, entran con contraseña (Argon2id) y después un **código de un solo uso enviado a su correo** (AUT-09), con el mismo formulario y el mismo campo "código de verificación". No existe ningún camino de login distinto para el admin. **Factor extra del admin, invisible para los demás** (recomendado, porque el buzón del admin sería el eslabón débil): el servidor, tras identificar internamente que la cuenta es admin, exige además un TOTP (o clave de seguridad) que el admin teclea **en el mismo campo**, a continuación del código del correo (p. ej. 8 dígitos del correo + 6 del TOTP). El campo es idéntico para todos (mismo `maxlength` amplio, misma etiqueta, sin indicación de longitud); para un usuario normal, dígitos de más hacen fallar el paso con la misma respuesta genérica. El tiempo de verificación se iguala (se calcula también un TOTP ficticio para no-admin). **Paso 2 siempre presente en cada login nuevo, sin "recordar dispositivo"** para nadie en el MVP (así su frecuencia no delata el rol).
6. **Los endpoints admin devuelven 404 idéntico** al de una ruta inexistente para cualquier sesión que no sea admin (no 401 ni 403). Mismo cuerpo, mismas cabeceras y mismo tiempo que un 404 genérico.
7. **La interfaz admin se entrega solo tras la autenticación**: el front base es idéntico para todos; tras el login, el cliente pide `GET /api/v1/me` (misma forma para todos). Los módulos de UI admin viven en un paquete cuya URL es opaca y solo se sirve a sesiones admin (el resto recibe el 404 genérico). La navegación admin se inyecta después, sin cambiar el HTML inicial.
8. **Admin creado fuera de banda** (comando CLI en el servidor o migración con secreto), nunca por registro ni por API pública. Sin ruta de "promoción" accesible por HTTP.
9. **Defensa en profundidad opcional por red**: permitir el acceso admin solo desde IP/rango (VPN, WireGuard) evaluado **después** de autenticar y respondiendo con la misma respuesta genérica ("usuario o código inválido") si la IP no coincide, de modo que el atacante no sepa si falló la contraseña, el código o la IP.

**Salvedades honestas** (documentar para no prometer de más): quien controle el buzón de un usuario normal supera su segundo paso (AUT-09), pero en el admin le faltaría el factor extra; un atacante con acceso de red a la cuenta (sesión robada) verá la UI admin; el correo de aviso de inicio de sesión llega solo al dueño; los registros y paneles internos sí distinguen roles (están en la zona de confianza). La indistinguibilidad se garantiza frente a un observador externo sin credenciales de admin.

| ID | Control | Fase | Prior. | Verificación |
|---|---|---|---|---|
| ADM-01 | Un solo endpoint y una sola pantalla de login; ninguna ruta, botón, texto o comentario hace referencia a "admin" en el HTML/JS público | MVP | Crítica | `grep -ri admin` sobre el bundle público y respuestas de login: cero coincidencias; escaneo de rutas comunes (`/admin`, `/wp-admin`, `/login-admin`...) da 404 idéntico al de cualquier ruta inexistente |
| ADM-02 | Respuesta uniforme en los **dos pasos** del login (cuerpo, código, cabeceras, tamaño) para usuario normal, admin, usuario inexistente y contraseña errónea (esta última con el mismo mensaje genérico; el paso 1 siempre devuelve `desafio_id`) | MVP | Crítica | Test diferencial automatizado comparando los cuatro casos campo a campo |
| ADM-03 | Tiempos constantes: un solo Argon2id por intento; hash ficticio para inexistentes; envío de correo asíncrono (no filtra por latencia); verificación de TOTP real o ficticia con el mismo coste; no hay ramas por rol antes de autenticar | MVP | Alta | Medición estadística de latencias entre casos (diferencias no significativas) |
| ADM-04 | Rol/claims solo en el servidor (sesión); autorización recalculada en cada petición; el cliente nunca envía ni lee un rol para decidir permisos | MVP | Crítica | Test: modificar cookie, cuerpo o cabeceras para "ser admin" no concede acceso; revisión de código |
| ADM-05 | **Factor extra del admin** (TOTP o clave de seguridad) además del código por correo que todos reciben, integrado en el mismo campo del paso 2 y sin pista visible; sin login de admin posible con solo contraseña + correo | MVP | Crítica | Intentar login admin con contraseña correcta y el código del correo pero sin TOTP: falla con la misma respuesta genérica; el flujo de usuario normal muestra el mismo paso 2 y el mismo campo **[C1, contrato provisional]** Rige `/v1/admin/*` y se incluye entre los criterios de salida de X1 (cabecera `X-Admin-Step-Up`). |
| ADM-06 | Rutas y paquete de UI admin con nombres opacos, servidos solo a sesiones admin; para el resto devuelven el 404 genérico. Sin sourcemaps públicos | MVP | Alta | Petición sin sesión y con sesión normal al recurso admin: respuesta byte a byte igual a 404 genérico |
| ADM-07 | Endpoints admin: 404 uniforme para no admin (no 401/403); misma latencia que un 404 normal | MVP | Alta | Test diferencial de respuesta y tiempo |
| ADM-08 | Creación y baja de admins solo fuera de banda (CLI/migración), con registro de auditoría; mínimo de admins; sin cuentas compartidas | MVP | Alta | No existe endpoint HTTP de promoción; la creación queda en el log de auditoría |
| ADM-09 | Reautenticación (step-up) y A2F reciente para acciones sensibles (borrar usuarios, ver datos de voz, cambiar cuotas); sesión admin con caducidad corta (**60 min de inactividad y 8 h absolutas**; ventana de sesión elevada de 15 min) | Post (MVP: caducidad corta) | Alta | Acción sensible tras 15 min exige código de nuevo; la sesión admin caduca a los 60 min sin uso |
| ADM-10 | Restricción opcional por red/IP/VPN para el rol admin, evaluada tras autenticar y con respuesta genérica | Post | Media | Login admin desde IP no permitida: misma respuesta genérica de fallo. Disparador: más de un admin o datos de usuarios visibles al admin |
| ADM-11 | Alertas: inicio de sesión admin, fallos de A2F de admin y cambios de configuración notifican al canal interno (no visibles al usuario) | MVP | Alta | Alerta recibida en prueba controlada |
| ADM-12 | Mínimo privilegio dentro del admin: acciones admin separadas por permiso (p. ej. moderación vs configuración) | Post | Media | Matriz de permisos documentada. Disparador: más de un admin con distintas funciones |

### 4.3 Autorización por recurso (AZ)

| ID | Control | Fase | Prior. | Verificación |
|---|---|---|---|---|
| AZ-01 | Todo recurso (proyecto, job, video, muestra de voz, voz clonada) tiene `owner_id`; toda consulta filtra por `owner_id` de la sesión **dentro de la consulta a BD** (no "buscar y luego comprobar") | MVP | Crítica | Test IDOR: usuario A pide recursos de B por ID: 404 uniforme. Revisión de que no hay accesos por ID sin filtro. **Excepción explícita**: las voces `incluida` (05 §3.10, doc 12 §3.3) no tienen `owner_id`: lectura para cualquier usuario autenticado y escritura solo admin |
| AZ-02 | Identificadores no secuenciales (ULID/UUIDv4/aleatorios); nunca construir rutas de disco con ids del usuario sin validar (path traversal en `proyecto_id`, ver doc 01 §8) | MVP | Alta | Test con `../`, `%2e%2e`, rutas absolutas y nombres con NUL |
| AZ-03 | Descarga de MP4/PNG autenticada y autorizada por el `back` (o URLs firmadas de corta vida), nunca un `/media` público | MVP | Alta | Acceso sin sesión o de otro usuario: 404 |
| AZ-04 | Denegar por defecto: cada handler declara explícitamente su política; las rutas nuevas sin política fallan en CI | MVP | Alta | Test de arranque que lista rutas sin política |
| AZ-05 | Protección contra mass assignment: DTOs de entrada con campos explícitos (`deny_unknown_fields`), nunca deserializar directamente al modelo de BD | MVP | Alta | Enviar `owner_id`/`role` en el cuerpo: ignorado o rechazado |
| AZ-06 | Los endpoints internos (`/internal/*`) solo para workers autenticados (sección IPC), no alcanzables desde el proxy público | MVP | Crítica | Petición pública a `/internal/*`: 404 desde el proxy |

### 4.4 Validación y sanitización de entradas (VAL)

| ID | Control | Fase | Prior. | Verificación |
|---|---|---|---|---|
| VAL-01 | Validar por **esquema tipado** en el borde (longitud, tipo, rango, formato) y rechazar lo no esperado; límites de tamaño de cuerpo por ruta | MVP | Crítica | Fuzzing básico y pruebas de límites en cada DTO |
| VAL-02 | Nombre de usuario: allowlist de caracteres, normalización Unicode (NFKC), prevención de homógrafos y nombres reservados/ofensivos; correo: validación sintáctica, normalización, bloqueo opcional de dominios desechables | MVP | Media | Tests con homógrafos y mayúsculas |
| VAL-03 | **Inyección NoSQL**: nunca pasar JSON del cliente como filtro; construir filtros con valores tipados (strings/ObjectId); rechazar claves que empiecen por `$` o contengan `.`; sin `$where` ni JS en servidor Mongo | MVP | Crítica | Test con `{"$ne": null}` en login y búsquedas: rechazado |
| VAL-04 | Salida: escapar por contexto; las plantillas del front usan `textContent`, nunca `innerHTML` con datos del usuario (guiones, nombres, títulos) | MVP | Alta | Guion con `<img onerror>` se muestra como texto |
| VAL-05 | Guion del usuario: límite de longitud y de escenas, normalización Unicode, eliminación de caracteres de control; tratado siempre como **dato no confiable** (ver PI) | MVP | Alta | Tests con caracteres de control y Unicode bidireccional |
| VAL-06 | Cabeceras de seguridad y CSP también para el front (ver PRX-03) | MVP | Alta | Escáner de cabeceras |
| VAL-07 | Subidas de archivo: ver VOZ | MVP | Crítica | Ver VOZ |
| VAL-08 | Errores genéricos al cliente; el detalle técnico solo en logs internos, con un id de correlación | MVP | Media | Provocar un error: no hay traza ni rutas internas en la respuesta |

#### Estado en el flujo local (2026-11-24)

Los controles VAL-01, VAL-04 y VAL-05 y, para el renderizador, REN-04, REN-05 y REN-08 ya tienen implementación y pruebas en el flujo local (HTTP, MCP, CLI, Chromium, FFmpeg, `say`, SQLite). Se registran como ENT-1 a ENT-3 en [SEGURIDAD-ENTRADAS](contratos/SEGURIDAD-ENTRADAS.md): validación central con límites por campo, CSP por hash en el HTML de escena, Chromium sin `--allow-file-access-from-files` y pruebas con cargas hostiles por destino (`scripts/check-security.sh`). En la lista de seguimiento quedan en `[~]`: falta lo que depende de la web (usuarios, contenedor `render`, Mongo, proxy). VAL-02 y VAL-03 no aplican al flujo local (sin cuentas ni Mongo). Desde el contrato v14 (2026-11-25) la subida de muestras de voz del modo local también valida consentimiento, tamaño, firma por contenido, duración y decodificación segura (VOZ-01 y VOZ-02 parcialmente, solo en local; el registro está en el equipo de la persona); siguen pendientes VOZ-03 (contenedor sin red), VOZ-05 (cifrado) y VOZ-06 (auditoría), todas de la web. Estado de los ítems de entrada: ENT-1 (VAL-01, VAL-04, VAL-05) y ENT-2/ENT-3 (REN-04, REN-05, REN-08) hechos en local; REN-01 y el registro completo de peticiones bloqueadas, diferidos hasta el render en contenedor; prompt injection (PI-01, PI-02, PI-08), diferido hasta el modo «LLM anfitrión» o la web pública.

### 4.5 Sandbox del renderizador de PNG (REN)

Es la superficie más crítica: Chromium ejecuta HTML escrito por un LLM que a su vez fue influido por el guion del usuario. Se asume que el HTML **es hostil**. La defensa se hace en capas: (1) validar y sanear antes, (2) ejecutar sin capacidades, (3) verificar la salida.

| ID | Control | Fase | Prior. | Verificación |
|---|---|---|---|---|
| REN-01 | **Contenedor aislado dedicado** `render`: sin interfaz de red (`network_mode: none` o red interna sin ruta de salida), sin DNS, sin acceso a metadatos del VPS (169.254.169.254), sin sockets del host | MVP | Crítica | Desde dentro: `curl` a cualquier IP/host, incluido `127.0.0.1` del host y metadatos, falla. Prueba con HTML que intenta `fetch`, `<img src=http://...>` y `@import`: ninguna petición sale (verificar con captura de tráfico en el host) |
| REN-02 | Usuario sin privilegios (UID no root), `read_only: true`, `tmpfs` para `/tmp` con tamaño limitado, sin volúmenes del host salvo un directorio de entrada de solo lectura y uno de salida efímero por job | MVP | Crítica | `id` != 0; escribir fuera de `tmpfs` falla; el volumen de entrada es `:ro` |
| REN-03 | Capacidades Linux mínimas: `cap_drop: [ALL]`, `no-new-privileges`, perfil seccomp por defecto o más estricto, perfil AppArmor/SELinux si existe; sin `--privileged`. Si Chromium requiere sandbox propio, preferir `--no-sandbox` **solo** si el contenedor ya aporta aislamiento equivalente (usuario sin privilegios + seccomp personalizado para namespaces) y documentarlo como riesgo residual | MVP | Crítica | `docker inspect` muestra las opciones; revisión documentada de la decisión sobre el sandbox de Chromium |
| REN-04 | **JavaScript desactivado** (desviación aplicada en el flujo local: el motor estático lo necesita para medir el DOM y el animado para `__setTime`; en su lugar solo corren los scripts constantes del compilador, autorizados por hash en la CSP de la escena, ENT-2) en el contexto de render (`javaScriptEnabled: false`; el compilador solo inyecta el ajuste de texto de forma controlada y sin datos del LLM, o se evita del todo). Sin `<script>`, sin `on*` handlers, sin `javascript:` URLs | MVP | Crítica | Test: HTML con `<script>` y `onerror` no ejecuta código (verificar con efecto observable) |
| REN-05 | **CSP estricta** inyectada por el compilador como meta/cabecera: `default-src 'none'; img-src data:; style-src 'unsafe-inline'; font-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'`. Si se usan fuentes locales, `font-src` solo hacia el origen local del render | MVP | Crítica | Test con `url(http://...)`, `@import`, `<link>`, `<iframe>`, `<object>`, `<embed>`, `<form action>`: bloqueados y sin tráfico |
| REN-06 | **Validador de allowlist antes de renderizar**: parsear el HTML con un parser HTML robusto (no regex), reconstruir un DOM saneado con allowlist de **etiquetas** (`div`, `span`, `p`, `svg`, `g`, `path`, `rect`, `circle`, `ellipse`, `line`, `polyline`, `polygon`, `text`, `tspan`, `defs`, `linearGradient`, `radialGradient`, `stop`, `clipPath`, `use` solo con `#id` local...) y de **atributos** (`id`, `class`, `style` saneado, `viewBox`, `d`, `x`, `y`, `width`, `height`, `fill`, `stroke`, `transform`, `opacity`...). Prohibir: `script`, `iframe`, `object`, `embed`, `link`, `meta`, `base`, `form`, `input`, `foreignObject`, `animate*`, `set`, `style` con `@import`, `image`/`img` con URL no `data:`, atributos `href`/`xlink:href` que no sean `#fragmento`, atributos `on*`. Rechazo, no "arreglo silencioso", si hay violación; contar el rechazo para el reintento del LLM (doc 02 §6.5) | MVP | Crítica | Corpus de pruebas hostiles (XSS clásicos, SVG con `<script>`, `foreignObject`, `use` externo, entidades, mutación XSS, `<!ENTITY>`) -> todos rechazados o neutralizados; pruebas de propiedad con fuzzing del parser |
| REN-07 | **CSS saneado**: allowlist de propiedades; prohibir `url()` (salvo `url(#id)` local y `data:` de imágenes aprobadas), `@import`, `@font-face` con origen externo, `expression`, `behavior`, `-moz-binding`, `content: url()` | MVP | Alta | Corpus de CSS hostil rechazado |
| REN-08 | **Sin lectura de archivos locales**: la página se carga desde una URL/ruta controlada (preferible `setContent` o una URL en un servidor interno efímero), nunca `file://` con directorio raíz amplio; Chromium lanzado con `--disable-file-system`/sin `--allow-file-access-from-files`; el directorio del job contiene solo fuentes y assets aprobados. Bloquear en la capa de red del navegador (interceptación de peticiones) todo lo que no sea `data:` o el origen local permitido | MVP | Crítica | HTML con `<img src="file:///etc/passwd">`, `<link href="file:///...">`: no se lee nada; log de peticiones bloqueadas |
| REN-09 | **Límites de recursos**: `mem_limit`, `cpus`, `pids_limit`, `ulimit` de ficheros y tamaño, **timeout duro por captura** (p. ej. 15-30 s) con `kill` del proceso y destrucción del contenedor/instancia tras cada job (o tras N jobs), límite de tamaño del HTML (p. ej. 256 KB), de nodos DOM (p. ej. 5000) y de profundidad | MVP | Alta | Test de bucle de CSS/DOM gigantesco: el job termina en el tiempo fijado; el contenedor no excede memoria |
| REN-10 | **Verificar la salida**: el worker acepta solo un PNG (cabecera mágica, dimensiones exactas esperadas, tamaño máximo, decodificación correcta con una librería segura); el contenedor de render no devuelve nada más. Opcional: filtro de contenido (texto prohibido) sobre el texto del DOM | MVP | Alta | Salida de otro tipo/tamaño: job fallido y contenedor destruido |
| REN-11 | Aislamiento adicional del render: separado del contenedor `llm`/`tts` y del `ai-orchestrator`; comunicación por volumen efímero o stdin/stdout, sin red compartida. Si se renderiza en el VPS, mantenerlo en una red Docker `internal: true` | MVP | Alta | `docker network inspect` confirma que no tiene salida |
| REN-12 | Chromium y dependencias con versión fijada (también por reproducibilidad del doc 02) y actualización periódica; seguimiento de CVE de Chromium | MVP | Alta | Versión fijada en el Dockerfile; proceso de actualización mensual |
| REN-13 | Capa extra opcional: ejecutar el render en una microVM o runtime de contenedor reforzado (gVisor/Kata/Firecracker) | Post | Media | Disparador: entrada de más usuarios no conocidos, o hallazgo de escape de Chromium |

### 4.6 Defensa contra prompt injection (PI)

El guion del usuario entra al prompt; el LLM escribe código; el código se ejecuta (renderizado). No existe filtrado perfecto del texto, así que el principio es: **el LLM no tiene autoridad, y su salida se trata como entrada no confiable**.

| ID | Control | Fase | Prior. | Verificación |
|---|---|---|---|---|
| PI-01 | Separación de roles: instrucciones de sistema fijas; guion del usuario siempre en un bloque de datos delimitado y declarado como contenido, nunca concatenado a instrucciones. Delimitadores no adivinables (aleatorizados por petición) | MVP | Alta | Revisión de plantillas de prompt; test con "ignora lo anterior..." |
| PI-02 | **Salida estructurada**: el LLM produce una **spec JSON** de escena (doc 02 §6.2) con decodificación restringida por esquema; el HTML lo compila el sistema a partir de plantillas. El HTML libre/SVG libre (nivel 2) solo va por el validador REN-06/REN-07 | MVP | Crítica | El LLM no puede producir etiquetas fuera del esquema; pruebas de inyección que intentan inyectar `<script>` a través del guion terminan rechazadas |
| PI-03 | El LLM **no tiene herramientas ni red ni acceso a archivos**: sin tool-calling, sin lectura de disco, sin llamadas HTTP | MVP | Crítica | Configuración del contenedor `llm` sin red de salida; revisión de que no hay herramientas habilitadas |
| PI-04 | Sin contexto cruzado entre usuarios: cada petición envía solo datos del propio usuario; sin memoria compartida ni caché de prefijo que mezcle contenido de usuarios distintos (cuidado con el "sistema propio de memoria" pendiente, README) | MVP | Alta | Test: dos usuarios con el mismo prefijo no ven datos del otro; revisar caché KV compartida |
| PI-05 | Límites de coste en prompts: tokens máximos de entrada y salida, número de reintentos (2 por escena), tope de razonamiento en modo thinking | MVP | Alta | Entrada sobredimensionada rechazada; contador de tokens en logs |
| PI-06 | Moderación de contenido del guion (categorías prohibidas, lista de términos, opcionalmente modelo clasificador local) y registro de rechazos; botón "reportar" | MVP (lista simple) / Post (clasificador) | Media | Guion con contenido prohibido es rechazado con mensaje genérico |
| PI-07 | No reflejar el prompt de sistema; no incluir secretos ni datos de otros usuarios en prompts; los errores del LLM no se devuelven crudos | MVP | Media | Revisión de prompts; test de extracción de prompt |
| PI-08 | Corpus de regresión de inyecciones (ataques conocidos) ejecutado en CI contra la tubería guion -> spec -> validador | Post | Media | CI verde con el corpus; nuevos casos se añaden con cada incidente |

### 4.7 Autenticación y firma de peticiones app <-> IA y workers pull (IPC)

| ID | Control | Fase | Prior. | Verificación |
|---|---|---|---|---|
| IPC-01 | Todo tráfico `back` <-> worker va por **mTLS obligatorio** con certificados de la CA interna (TLS-01..TLS-04): el worker verifica al `back` y el `back` verifica al worker; sin modo en claro ni fallback | MVP | Crítica | El worker rechaza un certificado inválido o de otra CA; el `back` rechaza un cliente sin certificado |
| IPC-02 | **Identidad por worker**: cada worker tiene credencial **propia** (no compartida): **certificado de cliente mTLS de corta vida** (TLS-03; su identidad URI se contrasta con el registro de workers) **y además** un token de worker rotable y revocable desde el `back`, guardado hasheado en servidor | MVP | Crítica | Revocar un worker en BD: su siguiente `claim` falla; dos workers no comparten credencial |
| IPC-03 | **Autorización por capacidad**: el `claim` solo entrega jobs que el worker declara y para los que está autorizado (`capabilities` verificadas en servidor, no confiadas). Los jobs `llm-twil-nc` solo para el worker del dueño | MVP | Alta | Worker sin capacidad `tts` no recibe jobs de TTS |
| IPC-04 | **Mínimo dato al worker**: enviar solo lo necesario para el job (guion/escena), sin correo ni nombre de usuario; la muestra de voz se entrega con URL firmada de corta vida solo a workers con capacidad TTS y se borra del contenedor al terminar | MVP | Alta | Inspección del payload de `claim`: sin PII innecesaria |
| IPC-05 | **Firma de resultados y anti-replay**: cada petición del worker incluye `timestamp`, `nonce` y firma HMAC (o firma asimétrica) sobre método, ruta, cuerpo y marca de tiempo; el servidor acepta ventana corta (p. ej. +-60 s), guarda nonces usados y los rechaza si se repiten; `complete` es **idempotente** y atado a un `lease_id`/job concreto | MVP | Alta | Reenviar una petición firmada: rechazada; petición con cuerpo alterado: firma inválida; reloj desfasado: rechazada |
| IPC-06 | **El `back` no confía en el worker**: valida el esquema de cada resultado (tipos, tamaños, PNG/audio verificados), límites de tamaño, que el `job_id` y el lease pertenezcan a ese worker y que el job esté en el estado esperado; nunca ejecuta ni renderiza el contenido recibido; los artefactos HTML/SVG devueltos para mostrar se sirven como descargas con `Content-Disposition` y tipo seguro, nunca como HTML en el dominio principal | MVP | Crítica | Worker simulado devuelve campos extra, archivo enorme o job ajeno: rechazados |
| IPC-07 | Leases con caducidad, heartbeat y reintentos idempotentes; límite de jobs reclamables por worker y por unidad de tiempo; un worker anómalo (muchos fallos) se suspende automáticamente | MVP | Media | Test de worker que no responde: el job vuelve a la cola |
| IPC-08 | Alertas por actividad anómala de worker (IP nueva, volumen inusual); rotación programada de credenciales de worker y procedimiento de revocación de emergencia documentado | Post | Media | Simulacro de rotación sin interrupción |
| IPC-09 | Si algún día hay un worker en otro host: `/internal/*` en un *hostname* aparte, solo con certificado de cliente de la CA interna y restringido a la IP/rango del host | Post | Media | Petición a `/internal/*` sin credencial: rechazada en el handshake. Disparador: primer worker fuera del VPS |

### 4.8 Subida y uso de voz clonada (VOZ)

Esta sección está alineada con [`legal/politica-de-voz-clonada-y-consentimiento.md`](legal/politica-de-voz-clonada-y-consentimiento.md) (quién puede subir una voz §2, casilla y registro §3, finalidad y límites §4, conservación §5, marcado §6, revocación del titular §7, datos sensibles §8) y con 05 §3.10. Si el texto legal cambia (revisión del abogado), se actualizan juntos estos controles y esa política. El marcado sintético se detalla en SIN-01..SIN-03 (§4.19) y la denuncia de un titular de voz, en MOD-01/MOD-02.

| ID | Control | Fase | Prior. | Verificación |
|---|---|---|---|---|
| VOZ-01 | **Atestación en CADA subida de voz** (reemplaza la casilla única anterior): antes de aceptar la muestra el servidor exige la atestación de `docs/legal/politica-de-voz-clonada-y-consentimiento.md` §3 (texto completo visible, no un enlace; una casilla sin premarcar; no reutilizable de una subida anterior) con 5 declaraciones: voz propia o autorización expresa de su titular mayor de edad; no es figura pública ni tercero sin permiso; uso solo en sus videos; no suplantar ni engañar; entiende suspensión, borrado y su responsabilidad. Se guarda en `voces_referencia.atestacion` (versión, **SHA-256 del texto exacto mostrado**, idioma, fecha UTC, declaraciones) y en `aceptaciones` (`accion = voz_subida`, misma transacción; 05 §3.21) junto con `muestra_sha256`. El servidor rechaza (409 `LEGAL_VERSION_STALE`) si el hash no es el del texto vigente. **Consentimiento explícito y registrado**: casilla específica "tengo derecho y consentimiento de la persona cuya voz subo; es mi propia voz o tengo autorización", con marca de tiempo, versión del texto, usuario (cuenta propietaria) y SHA-256 del archivo de muestra, guardada en BD (05 §3.10). **No se guarda IP** (ni en claro ni hasheada; decisión unificada con 05 §3.10/§10, el README y `docs/legal/politica-de-voz-clonada-y-consentimiento.md` §3). *Nota para el abogado*: si exige más prueba de consentimiento (IP hasheada, o conservar el registro tras borrar la voz), se añade como campo opcional con migración (05 §3.10) y se actualizan privacidad y política de voz; hasta entonces, sin IP. El texto de la casilla es el de la política de voz §3 (propia o autorización escrita de un titular **mayor de edad**, finalidad única, borrable, marcado como contenido generado por IA) y su versión (`texto_version`) se registra. Preferible un **texto de verificación** que el titular lee en voz alta (frase aleatoria por intento) para dificultar subir voces ajenas grabadas | MVP (casilla + registro); Post (frase de verificación / comparación de voz con la lectura) | Crítica | Sin atestación registrada (y con el hash del texto vigente) no se puede crear una voz, ni la 2.ª ni la 3.ª con la atestación de la 1.ª; el documento de consentimiento no contiene IP (prueba sobre el esquema de `voces_referencia`); metadatos del consentimiento consultables por el admin (nunca la muestra) |
| VOZ-02 | **Validación de archivo**: tamaño máximo (p. ej. 10 MB), duración (p. ej. 15-60 s), allowlist de formatos (WAV/MP3/OGG) por **magic bytes** y decodificación real, no por extensión ni `Content-Type`; re-codificación del audio a un formato interno canónico (p. ej. WAV PCM mono 16 bits) en un proceso aislado; descartar metadatos; rechazar polyglots y archivos corruptos | MVP | Crítica | Corpus de archivos hostiles (extensión falsa, cabeceras corruptas, bombas de descompresión, ficheros con metadatos enormes): rechazados sin colgar el servicio |
| VOZ-03 | Procesar el audio **en un contenedor aislado sin red** con límites de tiempo, memoria y CPU (los decodificadores son superficie de ataque) | MVP | Alta | El contenedor de procesado no tiene red; el archivo hostil agota el timeout y se mata |
| VOZ-04 | **Antiabuso de deepfake**: la voz clonada solo es utilizable por su propietario (nunca compartible ni descargable como modelo); prohibición en términos de uso de suplantar, bloqueo de voces de famosos si se puede detectar (comparación con lista de voces protegidas), límites de voces por cuenta, **marca de agua** o aviso "contenido generado por IA" en el audio/video o metadatos, canal de denuncia y baja rápida (MOD-01/MOD-02/VOZ-10: **bloqueo automático e inmediato** de la voz al recibir una denuncia con objetivo identificable, política de voz §7, doc 13 §8.4). **Prohibición explícita** de imitar a terceros sin permiso y de figuras públicas, visible en la pantalla de subida y en la AUP (política de uso aceptable §2.1). Quedan prohibidas por términos las voces de menores, fallecidos sin autorización y personas públicas (política de voz §2). La voz no se usa para entrenar, afinar, evaluar, identificar ni autenticar (política §4). Marca y aviso: SIN-01..SIN-03 | MVP (términos, límite de 3 voces por cuenta, aviso visible y marca técnica de metadatos: SIN-01/SIN-02, denuncia); Post (detección de famosos; marca de agua robusta: SIN-03) | Alta | El intento de usar la voz de otra cuenta devuelve 404; un video exportado lleva el aviso |
| VOZ-05 | **Almacenamiento y retención**: cifrado en reposo, acceso restringido, borrado definitivo al borrar la voz o la cuenta (incluida la copia en workers y backups según política), retención mínima: el archivo subido no se conserva tras recodificar; se conservan la muestra normalizada y los derivados **180 días tras el último uso** (aviso a los 150) o hasta que el usuario la borre; el borrado es inmediato en BD y archivos, los videos ya generados siguen su regla (21 días), las copias de seguridad rotan en <= 35 días y al restaurar se reaplican los borrados (05 §9, política de voz §5); permisos de solo lectura para el proceso de síntesis. **Cifrado por archivo con clave propia** (doc 10 §2.9) para que el **borrado criptográfico** (destruir la clave) deje ilegibles también las copias en workers y backups; al cerrar una denuncia que procede se borran el embedding y la caché en <= 24 h y la muestra en <= 7 días, y se guarda solo la huella SHA-256 en `huellas_bloqueadas` (24 meses, 05 §3.24). Solo aplica a voces `propia`: el recolector y la saga de cuenta filtran por `tipo = propia`; las `incluida` no se borran ni caducan | MVP | Alta | Borrar la voz elimina archivos y registros; prueba de borrado en worker; la voz caducada (180 días) se borra por el recolector; destruir la clave de archivo hace ilegible una copia restaurada; una voz `incluida` sobrevive al borrado de cualquier cuenta |
| VOZ-06 | Registro de auditoría de creación, uso y borrado de voces (quién, cuándo, para qué job), sin guardar el audio en logs. Acciones de admin y sistema en `auditoria_admin` (05 §3.15): `voz_bloquear` (sistema), `voz_restablecer`, `voz_borrar`, `video_retener`, `video_liberar`, `contranotificacion_registrar`, `strike_aplicar`, `reporte_ver`, `reporte_resolver`, `reporte_descartar`; todas con `motivo` sin datos personales y el id del caso | MVP | Media | Eventos presentes en el log de auditoría; ninguna ruta devuelve audio |
| VOZ-07 | Tratar la muestra como **dato biométrico potencial** (GDPR art. 9 si se usa para identificar): evaluar base legal (consentimiento explícito), incluir en la evaluación de impacto (DPIA) y en la política de privacidad; avisos por jurisdicción (p. ej. consentimiento escrito en Illinois/Texas) solo si el abogado lo exige (política de voz §8) | MVP (evaluación y texto) | Alta | Documento de base legal y DPIA breve |

Controles adicionales de bajo costo para la voz (no piden datos nuevos; la atestación por muestra es VOZ-01):

| ID | Control | Fase | Prior. | Verificación |
|---|---|---|---|---|
| VOZ-08 | **Tope de 3 voces propias por cuenta** (las 2 `incluida` no cuentan) aplicado en el servidor con filtro atómico en la inserción (no solo en el front); rate limit de subidas por cuenta y por día (CUO) para frenar la prueba masiva de voces ajenas | MVP | Alta | Test: la 4.ª subida de una voz propia devuelve 409 y no consume la atestación; usar las voces incluidas no cuenta para el tope; 20 subidas en un día activan el límite |
| VOZ-09 | **Señal de reutilización de muestra**: `consentimiento.muestra_sha256` indexado; si el mismo hash aparece en dos cuentas, se marca para revisión (no se compara audio ni se identifica a nadie) | MVP | Media | Test: misma muestra en dos cuentas genera una alerta interna sin leer el audio |
| VOZ-10 | **Denuncia, bloqueo automático y retirada**: botón "Reportar abuso" en el reproductor y en `/app/voz` y formulario público `/reportar` (MOD-01); una denuncia `voz_abuso` con objetivo identificable pone la voz en `estado = bloqueada` **de inmediato y de forma automática (< 5 min; no se espera a un humano)**: cancela trabajos con esa voz, marca `pistas.voz = obsoleta` en los proyectos que la usan, la muestra y los derivados quedan en cuarentena y `POST /projects/{id}/voice` responde `423 VOICE_BLOCKED`; avisa al propietario sin revelar al denunciante (con derecho a **contranotificación**, MOD-07). Los videos generados con esa voz pasan a `retenido` (sin borrar, `expira_en` congelado, tope 60 días) según el criterio de doc 13 §8.4. La voz **solo se restablece (`voz_restablecer`) o se borra (`voz_borrar`) por decisión humana** con motivo y auditoría; si procede la denuncia: borrado criptográfico, huella en `huellas_bloqueadas`, retiro de videos y strikes (doc 13 §8.9) | MVP | Alta | Simulacro: denuncia -> voz `bloqueada` en < 5 min sin intervención humana; síntesis con voz bloqueada devuelve 423; videos `retenido` no descargables; restablecer devuelve voz y videos; auditoría presente |
| VOZ-11 | **Texto de atestación versionado y firmado en el catálogo** (`documentos_legales.codigo = atestacion_voz`, ACE-04): cualquier cambio del texto crea versión nueva y fuerza la nueva versión en la siguiente subida; el admin no puede editar una versión publicada | MVP | Alta | Test: intentar editar una versión publicada falla; la subida con hash antiguo devuelve 409 |
| VOZ-12 | **Aviso en el producto** junto al botón de subir: "No subas voces de otras personas sin su permiso ni de personas públicas. Si lo haces, podemos bloquear la voz y tu cuenta." y vínculo a la política de voz | MVP | Media | Revisión de UI (07) |
| VOZ-13 | **Voces incluidas** (doc 12): las 2 voces `incluida` son sintéticas de procedencia controlada (licencia, fuente y atribución registradas en 05 §3.10 y mostradas en "Créditos y licencias"), no llevan consentimiento ni atestación ni caducidad, no cuentan para el tope de 3, solo las gestiona el admin (puede escuchar las incluidas, no las propias) y heredan SIN-01/SIN-02 (`tts_voice_type=included`); `VozRef` es un enum `Incluida\|Propia` y una `propia` solo la usa su propietario | MVP | Media | Test: borrar una cuenta no borra ni altera las incluidas; usuario B no puede usar la `propia` de A (404) pero sí la incluida; la 4.ª voz propia falla aunque haya incluidas |

### 4.9 Correo por API HTTPS (COR)

El envío se hace por la API HTTPS de un proveedor (recomendado en doc 10 §4.5: Resend primario y Brevo o SES de respaldo, con conmutación automática; precios por confirmar), detrás del puerto `Mailer` con adaptadores intercambiables (doc 04 §5.2). Los controles son los mismos para cualquier proveedor.

| ID | Control | Fase | Prior. | Verificación |
|---|---|---|---|---|
| COR-01 | Dominio de envío con **SPF, DKIM y DMARC** (`p=quarantine` o `reject` tras observar), llamadas a la API solo por HTTPS con verificación de certificado (TLS-08), clave de API en el almacén de secretos | MVP | Alta | Prueba de entregabilidad y cabeceras `Authentication-Results` pass |
| COR-02 | **Sin relay**: el contenido y el destinatario los decide el servidor (el cliente nunca pasa destinatario libre ni cuerpo); inyección de cabeceras imposible (validar saltos de línea en el correo); plantillas fijas | MVP | Crítica | Test con `\r\n` y `Bcc:` en campos: rechazado |
| COR-03 | Límites de envío por cuenta, por IP y por destinatario (verificación, recuperación, reenvíos), con cola y reintentos; el envío es asíncrono para no filtrar existencia por tiempo | MVP | Alta | 10 solicitudes seguidas de reenvío a un mismo correo: solo se envían las permitidas |
| COR-04 | **Anuncios**: solo con base legal (consentimiento o interés legítimo bien documentado), enlace de baja de un clic, cabeceras `List-Unsubscribe`, envío desde un canal separado de los correos transaccionales (subdominio distinto) para proteger la reputación; solo admin puede lanzarlos y con A2F reciente | MVP (transaccionales) / Post (anuncios) | Media | Baja efectiva en < 1 min; campañas separadas |
| COR-05 | Enlaces de los correos con `https`, host fijo desde configuración (no desde la cabecera `Host` de la petición, para evitar *host header injection* en el enlace de recuperación) | MVP | Alta | Petición con `Host` falso: el enlace del correo sigue siendo el del dominio configurado |
| COR-06 | Gestión de rebotes y quejas (baja automática de direcciones inválidas) | Post | Baja | Webhook (autenticado por firma, sobre HTTPS) o proceso de rebotes |
| COR-07 | **Correo de códigos de acceso (AUT-09)**: el proveedor ve el correo y el código por diseño, así que: proveedor con retención corta y acuerdo de tratamiento (DAT-06); mensaje mínimo (solo código y aviso); caducidad de 10 min; sin registrar el cuerpo en logs ni en el adaptador `log` en producción; si la API falla, el login **falla cerrado** (nunca se omite el paso 2) y la cola de envío reintenta con tope; timeouts y *circuit breaker*; adaptador `log` y `memory` prohibidos con `FERIMENTY_ENV=production` | MVP | Crítica | Test: con la API caída el login no abre sesión; el adaptador `log` no arranca en producción; el código no aparece en logs |

| COR-08 | **Avisos de cambios legales (`aviso_legal`)**: plantilla fija, **sin enlace que acepte ni inicie sesión** (solo enlace https de host fijo (COR-05) a la página pública del cambio y a los textos; la aceptación exige iniciar sesión, igual que AUT-09), prioridad baja, lotes escalonados y presupuesto diario máximo (doc 10 §4.4), `idempotency_key` por `cambio_id + usuario_id + aviso_numero`, sin datos personales más allá del nombre de usuario | MVP | Media | Test: una campaña de N usuarios no excede el presupuesto diario ni desplaza a `a2f`; el correo no contiene token ni enlace de acceso |

### 4.10 Secretos (SEC)

| ID | Control | Fase | Prior. | Verificación |
|---|---|---|---|---|
| SEC-01 | Ningún secreto en el repositorio, en imágenes, en `docker-compose.yml` ni en logs; escaneo de secretos en CI y *pre-commit* | MVP | Crítica | `gitleaks`-equivalente en CI sin hallazgos; revisión del historial |
| SEC-02 | Almacén de secretos proporcional: en el MVP, **Docker secrets** o ficheros montados con permisos `0400` fuera del repo; rotación documentada; en Post, un gestor dedicado | MVP (básico) / Post (gestor) | Alta | Secretos se leen de ficheros/secrets, no de variables de entorno visibles en `docker inspect` |
| SEC-03 | Un secreto distinto por entorno y por finalidad (BD, API de correo, firma de sesión, HMAC de códigos, tokens de worker); mínimo privilegio en la BD (usuario de la app sin rol de administración) | MVP | Alta | Credenciales de producción distintas de desarrollo; usuario Mongo sin `root` |
| SEC-04 | Rotación: calendario (p. ej. cada 90 días) y procedimiento de rotación de emergencia ensayado | Post | Media | Simulacro de rotación |
| SEC-05 | Los workers (contenedores) reciben su token y su certificado solo por Docker secrets / `tmpfs`, nunca en la imagen; el directorio de trabajo se limpia tras cada job y no se conserva copia de datos de usuario más tiempo del necesario. En la Mac de desarrollo, disco cifrado (FileVault) y datos sintéticos (SDL-09) | MVP | Alta | Imagen sin credenciales; directorio de trabajo vacío tras cada job |

### 4.11 Hardening de Docker y del VPS (DOC)

| ID | Control | Fase | Prior. | Verificación |
|---|---|---|---|---|
| DOC-01 | Imágenes mínimas (distroless/slim), con versión y *digest* fijados, construidas en CI, analizadas por vulnerabilidades; sin herramientas de compilación en la imagen final | MVP | Alta | Informe del escáner sin críticas abiertas |
| DOC-02 | Todos los contenedores como **usuario no root**, `read_only: true` salvo `tmpfs`/volúmenes necesarios, `cap_drop: [ALL]` (añadir solo lo imprescindible), `security_opt: [no-new-privileges:true]`, sin `privileged`, sin montar `/var/run/docker.sock` | MVP | Crítica | Script de auditoría sobre `docker inspect` de todos los contenedores |
| DOC-03 | **Redes internas**: red `edge` (solo `proxy`), red `app` interna (`internal: true`) para `back`/`front`/workers, red `data` interna para `mongo` sin salida a internet, red `pki` interna para la CA; `render` y `llm` sin red de salida; solo `proxy` publica puertos (80 solo para ACME y redirección, 443) y `back` con salida limitada solo a la API de correo (HTTPS, filtrada por dominio) | MVP | Crítica | `docker network inspect`; escaneo de puertos desde fuera: solo 80/443 (y SSH restringido) |
| DOC-04 | Límites de recursos (`mem_limit`, `cpus`, `pids_limit`), `oom_score_adj` bajo para Mongo (ya previsto en doc 03), *healthchecks*, `restart` controlado | MVP | Alta | `docker stats` respeta límites en prueba de carga |
| DOC-05 | VPS: SSH solo con llaves, sin root, `fail2ban` o equivalente, actualizaciones de seguridad automáticas del SO, cortafuegos del host (política de entrada denegada por defecto), Docker actualizado, `userns-remap` o rootless cuando sea viable | MVP | Alta | `ssh -o PasswordAuthentication=yes` falla; `nmap` solo muestra los puertos previstos |
| DOC-06 | MongoDB: autenticación activada, `bindIp` a la red interna, **TLS requerido (`requireTLS`) y certificado de cliente obligatorio** (TLS-09), sin puerto publicado, usuario con permisos mínimos por base de datos | MVP | Crítica | Conexión sin credencial desde otro contenedor: rechazada; puerto 27017 cerrado desde fuera |
| DOC-07 | Preparación para un worker en otro host (futuro): sin puertos entrantes en ese host, firewall activo, usuario sin privilegios, render en contenedor sin red, certificado de la CA interna y alcance únicamente al `back` | Post | Media | Lista de comprobación aprobada antes de añadir el primer worker externo. Disparador: decisión de escalar fuera del VPS |
| DOC-08 | Registro y actualización de imágenes base (calendario mensual) y *rebuild* ante CVE críticos | Post | Media | Calendario y evidencia de reconstrucciones |
| DOC-09 | Separación del render en otro host o VM si el riesgo lo justifica (ver REN-13) | Post | Media | Disparador: crecimiento de usuarios o hallazgo de escape |

### 4.12 Configuración del proxy (PRX)

| ID | Control | Fase | Prior. | Verificación |
|---|---|---|---|---|
| PRX-01 | TLS 1.2+ (preferible 1.3), certificados públicos automáticos por ACME/Let's Encrypt con renovación (ver TLS-07), redirección a HTTPS, **HSTS** (`max-age` >= 1 año, `includeSubDomains`, valorar `preload` cuando se estabilice), OCSP stapling | MVP | Alta | Escáner TLS (grado A) y prueba de HSTS |
| PRX-02 | **Límites**: tamaño máximo de body por ruta (API normal pequeña, ruta de subida de voz con límite propio), límites de cabeceras, de URI y de número de cabeceras; timeouts de lectura de cabecera, de cuerpo, de escritura e inactividad (anti-slowloris); límite de conexiones por IP | MVP | Alta | Prueba slowloris y de cuerpo enorme: conexión cerrada y 413/408 |
| PRX-03 | **Cabeceras de seguridad**: `Content-Security-Policy` estricta para el front (`default-src 'self'`, sin `unsafe-inline` si es posible, `frame-ancestors 'none'`, `base-uri 'none'`), `X-Content-Type-Options: nosniff`, `Referrer-Policy: no-referrer`, `Permissions-Policy` restrictivo, `Cross-Origin-Opener-Policy`/`Resource-Policy`; ocultar `Server` y versiones | MVP | Alta | Escáner de cabeceras sin hallazgos |
| PRX-04 | **Rate limiting** por IP y por cuenta/sesión, con cubos separados: login y registro (muy estricto), recuperación y reenvío de correo (estricto), subida de voz, creación de videos (acorde a cuotas), lectura general (laxo). Respuestas `429` con `Retry-After`. Considerar el límite por **cuenta** en la app (el proxy solo ve IP) | MVP | Crítica | Pruebas de carga que confirman 429 en los umbrales; el límite de login no se evade rotando cabeceras |
| PRX-05 | **Cabeceras de IP**: el proxy sobrescribe `X-Forwarded-For`/`Forwarded` (no se confía en lo que envía el cliente); el `back` solo acepta esas cabeceras desde el proxy; la IP real se usa para rate limit y para los logs del proxy (rotados a <= 14 días); no se persiste en BD de negocio (05 §10) | MVP | Alta | Petición con `X-Forwarded-For` falso: el log y el rate limit usan la IP real |
| PRX-06 | Filtrado: métodos HTTP permitidos por ruta, bloqueo de rutas `/internal/*` desde fuera salvo lo necesario para workers, normalización de rutas (dobles barras, `%2e`), rechazo de peticiones ambiguas (smuggling), HTTP/2 con límites de streams | MVP | Alta | Pruebas de smuggling y normalización |
| PRX-07 | Servir el front con cache apropiada, sin listado de directorios, sin ficheros de depuración ni sourcemaps; 404 uniforme | MVP | Media | Escaneo de rutas sin hallazgos |
| PRX-08 | Respuesta uniforme a rutas no existentes (mismo cuerpo/cabeceras/tiempo), necesaria para ADM-07 | MVP | Alta | Comparación de 404 de ruta ficticia vs ruta admin |
| PRX-09 | WAF/reglas OWASP CRS en modo detección y luego bloqueo; bloqueo geográfico opcional; protección DDoS volumétrica por el proveedor o un CDN (evaluar; si un CDN descifra el tráfico, revisar TLS-01 y la privacidad) | Post | Media | Disparador: primer ataque volumétrico o crecimiento del tráfico |

### 4.13 Cuotas blandas y control de abuso (CUO)

Complementa la política "sin límite" del doc 03 §7. Principio: no negar el servicio al usuario legítimo, pero limitar el daño del abusivo.

| ID | Control | Fase | Prior. | Verificación |
|---|---|---|---|---|
| CUO-01 | Cuota blanda por ventana móvil (prioridad `baja` al superarla), cuota dura anti-abuso (429), duración y escenas máximas, concurrencia por usuario (1 activo + 2 en cola), según doc 03 §7 | MVP | Crítica | Pruebas de carga con un usuario acaparador: otros usuarios mantienen su ETA |
| CUO-02 | Registro con fricción proporcional: correo verificado obligatorio, límite de registros por IP/subred y por tiempo, CAPTCHA o prueba de trabajo solo ante señales de abuso, bloqueo de dominios desechables | MVP | Alta | Script de registros masivos: bloqueado por límite |
| CUO-03 | **Admisión global**: tope de jobs en vuelo según RAM y capacidad; ETA > umbral difiere la entrada y avisa; protección de la cola contra desbordamiento (tamaño máximo de cola y de pendientes por usuario) | MVP | Alta | Inundación de jobs: la cola se acota, el servidor sigue respondiendo |
| CUO-04 | Contabilidad en **créditos de cómputo** y alertas de consumo anómalo por cuenta (p. ej. > N veces la mediana); suspensión manual rápida de una cuenta desde el admin | MVP (contador y suspensión) / Post (alertas automáticas) | Alta | Cuenta marcada abusiva queda suspendida y sus jobs cancelados |
| CUO-05 | Límite de tamaño total de almacenamiento por cuenta y retención (MP4 14-30 días, intermedios borrados) | MVP | Media | Cuota de disco aplicada; tarea de limpieza verificada |
| CUO-06 | Costos de terceros (API de correo, VPS adicional): topes de gasto y alertas en el proveedor | MVP | Media | Tope configurado |
| CUO-07 | Términos de uso y "uso razonable" con derecho a suspender y a reducir prioridad | MVP | Media | Texto publicado y aceptado en el registro |

### 4.14 Logs, auditoría y monitoreo (LOG)

| ID | Control | Fase | Prior. | Verificación |
|---|---|---|---|---|
| LOG-01 | Logs estructurados con id de correlación; **nunca** registrar contraseñas, tokens, cookies, códigos, contenido del guion completo, audio ni correos completos (enmascarar `u***@dominio.com` o usar un identificador interno) | MVP | Crítica | Revisión automática (regex) de logs en CI/staging sin patrones sensibles |
| LOG-02 | **Auditoría** de eventos de seguridad: registro, login ok/fallido (sin distinguir roles hacia fuera), cambios de contraseña/correo, verificaciones, acciones admin, creación/uso/borrado de voces, claim/complete de workers, rechazos del validador, cuotas excedidas | MVP | Alta | Eventos presentes para cada acción en pruebas |
| LOG-03 | Logs de auditoría **solo de escritura/append**, enviados fuera del host principal (o a un volumen aparte) para resistir manipulación; retención definida (p. ej. 90-180 días para seguridad; menos para accesos con IP) | MVP (local) / Post (remoto inmutable) | Media | Un admin del `back` no puede modificar la auditoría |
| LOG-04 | Alertas: picos de 401/429, fallos de A2F admin, rechazos del validador de HTML, jobs de worker fallidos, uso de CPU/RAM/disco, caducidad de certificados, fallos de backup | MVP (las básicas) | Alta | Alerta de prueba recibida |
| LOG-05 | Reloj sincronizado (NTP) en todos los hosts y workers (necesario para anti-replay y auditoría) | MVP | Media | `chronyc tracking`/equivalente sin deriva |
| LOG-06 | Panel o consulta de seguridad para el admin (solo tras A2F reciente), sin exponer datos personales innecesarios | Post | Baja | |

### 4.15 Datos, backups, privacidad (DAT)

| ID | Control | Fase | Prior. | Verificación |
|---|---|---|---|---|
| DAT-01 | **Backups cifrados** de MongoDB y del almacén (cifrado del lado del cliente antes de salir del VPS, clave guardada aparte), copia fuera del VPS, frecuencia según RPO (p. ej. diaria), retención limitada | MVP | Alta | Backup restaurado en entorno de prueba; el fichero no es legible sin la clave |
| DAT-02 | **Prueba de restauración** periódica (RTO/RPO medidos) y documentación del procedimiento | MVP (una vez) / Post (periódica) | Alta | Acta de restauración |
| DAT-03 | Cifrado en reposo del volumen de datos y de las muestras de voz (cifrado de disco del VPS o a nivel de aplicación para las voces); el cifrado en tránsito interno es obligatorio y se cubre en TLS-01..TLS-09 | MVP (disco + voces) | Alta | Verificación de configuración de cifrado |
| DAT-04 | **Minimización (GDPR)**: solo correo y nombre de usuario; sin IP en BD de negocio (ni en claro ni hasheada: sesiones, consentimientos, auditoría y reportes no la guardan; en logs del proxy, <= 14 días y anonimizada); sin datos extra "por si acaso"; sin analítica de terceros en el MVP; sin cookies innecesarias (solo la de sesión, que es esencial) | MVP | Alta | Inventario de datos (registro de tratamientos) revisado |
| DAT-05 | **Derechos del titular**: exportar y borrar cuenta y todos sus datos (proyectos, videos, voces, sesiones, logs asociados cuando proceda) en un plazo razonable; el borrado alcanza a workers y a backups por rotación (indicar el plazo en la política) | MVP | Alta | Borrado de cuenta de prueba elimina todo y se verifica en BD y disco |
| DAT-06 | Política de privacidad y términos claros, base legal por tratamiento, encargados (proveedor VPS, proveedor de correo) con acuerdo de tratamiento, información sobre transferencia fuera de la UE si aplica (workers y proveedores) | MVP | Alta | Documento publicado; lista de encargados |
| DAT-07 | Notificación de brechas: procedimiento para avisar a la autoridad (72 h) y a afectados si procede (ver sección 9) | MVP | Alta | Plantilla de notificación preparada |
| DAT-08 | Retención y borrado automático de datos temporales y de jobs fallidos; sin PII en artefactos intermedios | MVP | Media | Tarea de limpieza verificada |
| DAT-09 | Registro de tratamientos y DPIA (voz, posibles menores) | MVP (versión corta) | Media | Documento |
| DAT-10 | **Verificación real** de edad o consentimiento parental (estimación de edad, documento, proveedor externo): solo si cambia la política 18+ (si el servicio puede atraer a menores, GDPR art. 8 exige consentimiento parental bajo cierta edad). La puerta por declaración 18+ **no** es esto: es EDAD-01 (MVP) | Post | Media | Decisión documentada. Disparadores: los de 09 §6.6 (EDAD-03) |

### 4.16 Ciclo de desarrollo seguro (SDL)

| ID | Control | Fase | Prior. | Verificación |
|---|---|---|---|---|
| SDL-01 | **Auditoría de dependencias** en CI: `cargo audit` (RustSec) y `cargo deny` (licencias, fuentes, advisories, duplicados), `Cargo.lock` versionado, builds con `--locked`; fallo del pipeline ante vulnerabilidades altas | MVP | Alta | CI falla con una dependencia vulnerable de prueba |
| SDL-02 | **SBOM** generado en cada release (formato estándar, p. ej. CycloneDX/SPDX) y archivado; incluye imágenes (Chromium, llama-server, TTS, modelos) | MVP (generación) | Media | SBOM adjunto a cada release |
| SDL-03 | CI/CD: ramas protegidas, revisión de código obligatoria, `clippy`/`rustfmt`, tests, análisis estático, escaneo de secretos, escaneo de imágenes; `unsafe` prohibido salvo justificación (`#![forbid(unsafe_code)]` en crates propios) | MVP | Alta | Configuración del repositorio exportada |
| SDL-04 | Cadena de suministro: dependencias mínimas, fuentes verificadas (`cargo vet` o revisión de las críticas), checksums de **modelos** (LLM, TTS) y binarios descargados, licencias verificadas (TwIL-8B bloqueado en producción, ya en doc 03) | MVP | Alta | Checksums verificados en el build; test de CI del perfil `local-nc` |
| SDL-05 | Despliegue reproducible y firmado (imágenes firmadas, despliegue solo de *digests* aprobados); acceso de CI al VPS con credencial de mínimo privilegio | Post | Media | Disparador: más de un desarrollador o despliegues automáticos |
| SDL-06 | Pruebas de seguridad automatizadas: corpus hostil del validador (REN-06/07), pruebas diferenciales de admin (ADM-02/03/07), IDOR (AZ-01), inyección NoSQL (VAL-03), fuzzing de parsers de entrada | MVP | Alta | Suite en CI |
| SDL-07 | Revisión de seguridad antes del lanzamiento (autorevisión con este checklist + pentest externo o revisión por un tercero cuando haya presupuesto) | MVP (autorevisión) / Post (externa) | Alta | Acta de revisión |
| SDL-08 | Gestión de vulnerabilidades: suscripción a avisos de Rust, Chromium, Mongo, llama.cpp, Docker; SLA de parcheo (crítico 48 h, alto 7 días) | MVP | Media | Proceso escrito |
| SDL-09 | Entornos separados (dev/prod), sin datos reales en desarrollo, benchmarks con datos sintéticos | MVP | Media | Verificación del entorno |

### 4.17 Personas y procesos (PER)

| ID | Control | Fase | Prior. | Verificación |
|---|---|---|---|---|
| PER-01 | Inventario de accesos (quién puede entrar al VPS, a Mongo, al repo, a la API de correo, al DNS, a la CA interna) con revisión trimestral; baja inmediata al salir alguien | MVP | Alta | Lista actualizada y revisada |
| PER-02 | A2F obligatoria en las cuentas de **infraestructura** (proveedor VPS, DNS, repositorio, proveedor de correo, registrador del dominio); contraseñas en gestor | MVP | Crítica | Verificación de A2F activada en cada cuenta |
| PER-03 | Seguridad del dominio: bloqueo de transferencia, DNSSEC si es posible, DNS con A2F (un secuestro de DNS rompe todo el modelo) | MVP | Alta | Estado del dominio verificado |
| PER-04 | Equipo del desarrollador (incluida la Mac de desarrollo): disco cifrado, bloqueo de pantalla, actualizaciones, sin cuentas compartidas, sin datos reales ni claves de producción ni la clave raíz de la CA en ese equipo salvo durante su uso offline | MVP | Media | Lista de comprobación |
| PER-05 | Moderación y soporte: procedimiento para denuncias (voz, contenido), tiempos de respuesta y registro | MVP | Media | Procedimiento y buzón |

### 4.18 TLS en todos los enlaces y CA interna (TLS)

Decisión del dueño: **toda comunicación, interna o externa, va siempre por HTTPS/TLS**, sin excepciones ni modo "en claro" para depurar. Esto sustituye al "mTLS opcional" y al HTTP interno de versiones anteriores. Diseño en doc 04 §1.2 (tabla de enlaces, CA, emisión por servicio, compose).

**Mapa de enlaces y cifrado**

| Enlace | Mecanismo |
|---|---|
| Cliente -> proxy | TLS 1.2+/1.3 con certificado público Let's Encrypt (ACME en el proxy) |
| Proxy -> front y proxy -> back | mTLS, CA interna |
| Worker -> back (`/internal`), worker -> `llm`, endpoints de gestión | mTLS, CA interna |
| Back -> MongoDB | TLS requerido + certificado de cliente, CA interna |
| Back -> API de correo, back -> almacenamiento externo (si lo hubiera) | HTTPS con verificación contra las raíces del sistema |
| Volúmenes, `stdin/stdout` y sockets Unix dentro de un contenedor | No son red; permisos de sistema de archivos (REN-02, REN-11) |

**TLS público (Let's Encrypt/ACME).** El proxy obtiene y renueva los certificados por ACME (reto HTTP-01 en el puerto 80, que solo sirve el reto y la redirección, o TLS-ALPN-01 en el 443; DNS-01 si hicieran falta comodines). Cuenta ACME y certificados en volumen persistente; pruebas contra la CA de *staging*; registro DNS `CAA`; alerta si quedan menos de 14 días. Let's Encrypt solo cubre el tramo público: el tráfico interno jamás usa certificados públicos.

| ID | Control | Fase | Prior. | Verificación |
|---|---|---|---|---|
| TLS-01 | **Ningún enlace en claro**: todo enlace TCP entre cliente, proxy, front, back, workers, `llm`, Mongo, API de correo y almacenamiento usa TLS 1.2+ (1.3 preferido) con suites modernas. El puerto 80 solo atiende reto ACME y redirección. Sin variable, bandera ni perfil que desactive TLS (tampoco en desarrollo) | MVP | Crítica | Captura de tráfico en cada red Docker sin ningún byte en claro; escaneo de puertos del host: solo 80 (redirección/ACME) y 443; test de arranque: el binario no inicia si una URL de servicio es `http://` |
| TLS-02 | **CA interna propia**: raíz generada una sola vez **fuera del VPS** con un script versionado (`deploy/pki/pki-init`), clave cifrada y copia en almacén offline, vigencia ~10 años; **CA intermedia** (~1 año) en el contenedor `pki` (`step-ca` u otro), clave como Docker secret, red `pki` interna sin puertos publicados; en el VPS solo el certificado raíz público y la clave de la intermedia. Backup cifrado de `pki-data` | MVP | Crítica | La clave raíz no existe en el VPS ni en el repositorio (escáner de secretos); `pki` no es alcanzable desde fuera de la red `pki`; documento de procedimiento de generación revisado |
| TLS-03 | **Certificado por servicio en Docker**: cada servicio obtiene al arrancar su propio certificado (token de aprovisionamiento de un solo uso), con SAN = nombre DNS del servicio en la red Docker e identidad URI (`urn:ferimenty:svc:<nombre>`), usos de servidor y cliente, **vida de 24-72 h** y renovación automática al 66 % con recarga en caliente; clave privada generada en el servicio y guardada solo en `tmpfs` | MVP | Crítica | Inspección de cada servicio: certificado con vida <= 72 h y SAN correcto; matar `pki` 24 h no tumba nada hasta la caducidad; la clave no aparece en imágenes ni volúmenes |
| TLS-04 | **mTLS obligatorio** entre servicios: el servidor exige certificado de cliente válido (cadena hasta la CA interna, vigencia, usos) y autoriza por **identidad** con una lista por servicio/ruta (`/api` solo `proxy`; `/internal` solo `worker-*`; Mongo solo `backend`; `llm` solo `worker-llm`). Sin `skip_verify` ni `insecure` en ningún cliente. `llama-server`, que no verifica certificados de cliente, queda detrás de un sidecar TLS y solo escucha en loopback | MVP | Crítica | Pruebas negativas: sin certificado de cliente, con certificado de otra CA, caducado o con identidad no permitida, la conexión se rechaza en el handshake o con 403 |
| TLS-05 | **Rotación y revocación**: hoja automática (TLS-03); intermedia anual con solapamiento del *trust bundle* (vieja + nueva) y emisión de nuevas hojas; procedimiento y calendario para la raíz antes de su caducidad; **revocación** = certificados cortos + lista de identidades denegadas en el `back` y en Mongo + rotación de emergencia (nueva intermedia) ensayada | MVP (hoja e intermedia) / Post (CRL/OCSP interno) | Alta | Simulacro: rotar la intermedia sin cortar el servicio; revocar la identidad de un worker de prueba y ver su `claim` rechazado; alerta de caducidad < 7 días de intermedia y < 12 h de cualquier hoja |
| TLS-06 | **Verificación en CI** (bloquea el *merge*): (1) pruebas negativas de TLS-04 por servicio; (2) linter del `compose`, de los perfiles y del código que falla ante `http://` hacia servicios internos, `skip_verify`, `danger_accept_invalid_certs`, `tlsInsecure`, `tlsAllowInvalidCertificates`, `--insecure` y puertos publicados no previstos; (3) `testssl.sh` o `sslyze` contra el proxy (sin protocolos < 1.2, sin suites débiles); (4) prueba de renovación y recarga en caliente; (5) el e2e (`ci`) corre con certificados reales de una CA de pruebas | MVP | Alta | El pipeline falla al introducir cada anti-patrón; informe del escáner TLS adjunto a cada *release* |
| TLS-07 | **TLS público por ACME en el proxy**: renovación automática (Let's Encrypt), cuenta y certificados en volumen persistente, TLS 1.2+/1.3, HSTS, OCSP stapling, `CAA` en DNS, *staging* en pruebas, alerta con < 14 días para caducar, puerto 80 limitado a ACME y redirección | MVP | Crítica | Escáner TLS grado A; renovación forzada en *staging* con éxito; alerta de prueba recibida |
| TLS-08 | **Servicios externos solo por HTTPS verificado**: API de correo y almacenamiento externo (si se usa S3) con TLS 1.2+, verificación de cadena y nombre contra las raíces del sistema, sin proxy que descifre, salida limitada por dominio (cortafuegos del host o proxy de salida), claves de API en secretos, y adaptadores sin opción de HTTP | MVP | Alta | Test con un *mock* HTTPS de certificado inválido: el adaptador falla cerrado; reglas de salida de `back` comprobadas con `curl` a un dominio no permitido |
| TLS-09 | **MongoDB con `requireTLS`**, certificado de cliente obligatorio (no se activa `tlsAllowConnectionsWithoutCertificates`), `tlsAllowInvalid*` prohibidos, rotación de certificados con `rotateCertificates`; (Post) autenticación X.509 de la aplicación | MVP | Crítica | Cliente sin TLS o sin certificado: rechazado; el *healthcheck* y el *backup* también usan TLS |
| TLS-10 | **Operación sin atajos**: healthchecks, utilidades (`mongosh`, backup, métricas, puertos de gestión) y el entorno de desarrollo (`dev-mac`, con raíz de desarrollo por `make pki-dev`) usan TLS con certificados de la CA correspondiente; las métricas y la gestión no se publican; sin túneles de depuración en claro | MVP | Media | Revisión del compose y de los perfiles; el perfil `dev-mac` pasa los mismos linters |

### 4.19 Puerta de edad, moderación y reportes, contenido sintético (EDAD, MOD, SIN)

Fuente funcional: doc 09 §5-§6, §9-§10 y `docs/legal/` (términos §3, política de contenido y moderación, política de voz §6). Datos: 05 §3.1 (`terminos.mayoria_declarada`) y §3.19 (`reportes`). Decisión de edad: 18+ para el MVP (recomendación de 09, pendiente de confirmar por el dueño).

| ID | Control | Fase | Prior. | Verificación |
|---|---|---|---|---|
| EDAD-01 | **Puerta de edad por declaración**: casilla propia, sin premarcar, "tengo 18 años o más (o la mayoría de edad de mi país)", separada de la de términos (aunque los términos se acepten con una casilla única, doc 09 §12.7); el servidor exige `mayoria_declarada = true` junto con la aceptación de la versión vigente exacta del texto de la casilla (`documentos_legales.codigo = mayoria_edad`, ACE-01); sin la casilla responde 400 y **no crea nada** (ni cuenta ni registro del rechazo). **No se pide ni se guarda fecha de nacimiento, edad ni IP.** La respuesta del registro sigue siendo indistinguible exista o no el correo (AUT-06) | MVP | Crítica | Test: registro sin casilla -> 400 y cero documentos en `usuarios`, `credenciales`, `tokens_verificacion`; con casilla se persiste `terminos.{acuerdo_version, aceptado_en, mayoria_declarada, aceptacion_id}`, la fila `mayoria_edad` en `aceptaciones` y ningún campo de edad o IP; el validador rechaza `mayoria_declarada = false` |
| EDAD-02 | **Baja inmediata ante indicios de menor** (aviso de tutor, denuncia, declaración propia, hallazgo del admin o aviso de soporte): **suspensión inmediata** (`usuarios.estado = suspendido_menor`: sesiones revocadas, trabajos cancelados, voces bloqueadas, sin login con respuesta genérica, datos aún existentes para revertir un falso positivo), **verificación humana en <= 24 h (objetivo) con tope de 72 h** (al vencer se ejecuta el borrado salvo reversión explícita) y borrado inmediato con la saga de 05 §9.2 (`eliminacion.inmediata = true`, sin periodo de gracia; incluye voces y derivados), caso `reportes.tipo = menor` de prioridad crítica y acciones `menor_suspender`, `menor_verificar`, `menor_borrar`, `menor_revertir` en la auditoría; sin reabrir el caso ni guardar el correo del rechazado (solo su HMAC, EDAD-04) | MVP | Alta | Simulacro: cuenta marcada como menor queda `suspendido_menor` en < 5 min, el login falla con la respuesta genérica, y a las 72 h (o tras verificar) desaparece de BD y disco, sin gracia, con rastro de auditoría sin datos personales; revertir antes del borrado la restablece |
| EDAD-03 | **Disparadores de reevaluación** de 09 §6.6 vigilados con datos: casos `menor` por trimestre (consulta sobre `reportes`), quejas de padres o reguladores, campañas dirigidas a jóvenes, galería o compartición pública, pagos. Sin marketing ni imagen dirigidos a menores | Post | Media | Revisión trimestral registrada. Si se activa un disparador: DAT-10 |
| EDAD-04 | **Lista de bloqueo de re-registro por HMAC**: colección `correos_bloqueados` (05 §3.23) con HMAC-SHA256 del `correo_normalizado` y un **pepper** de servidor guardado en secretos (SEC; rotación conservando las dos claves hasta que expiren los HMAC), no un hash simple; motivos `menor_detectado` y `cierre_por_reincidencia`; retención **24 meses** [J] por TTL, renovable solo por decisión humana (`bloqueo_correo_alta`/`bloqueo_correo_baja` auditadas); el registro responde igual que uno normal (AUT-06) y no crea cuenta; no se registra el intento; se incluye en backups y se reaplica al restaurar. Limitación asumida: otro correo evade el bloqueo | MVP | Alta | Test: registro con un correo bloqueado devuelve la misma respuesta y tiempos que uno nuevo y no crea nada; la colección no contiene correos en claro; tras restaurar un backup la lista se reconstruye antes de abrir |
| MOD-01 | **Canal de denuncias** `/reportar` (formulario + correo) accesible sin cuenta, con cuatro tipos (contenido, derechos de autor, menor, abuso de voz; API `POST /reports` y `GET /reports/{id}?token=`, 04 §6.2), relación del denunciante (`titular_voz`, `representante`, `tercero`), declaración de buena fe, rate limit propio (PRX-04), respuesta idéntica exista o no el objeto, sin copiar el contenido denunciado; crea el documento de `reportes` (05 §3.19). Enlace "Reportar abuso" en pie de página y en el reproductor | MVP | Alta | Test: denuncia crea documento sin contenido ni IP; 10 denuncias seguidas desde una IP activan 429; objeto inexistente responde igual |
| MOD-02 | **Triage y plazos objetivo** (los de doc 13 §3.4, §8.6 y §12): menor: suspensión inmediata y verificación <= 24 h (tope 72 h); abuso de voz: **bloqueo automático < 5 min**, aviso al subidor <= 1 h, primera revisión humana <= 24 h (tope 72 h) y decisión <= 10 días hábiles tras la contranotificación; derechos de autor: 5 días hábiles; otros: 7 días, medidos con `atendido_en`; alerta si un caso crítico lleva > 1 h o uno de voz > 24 h sin atender; los plazos reales se validan con capacidad `[POR COMPLETAR]` | MVP | Alta | Métrica `reportes_edad_maxima_seg{prioridad}`; simulacro de denuncia de voz con suspensión dentro del plazo |
| MOD-03 | **Acceso admin mínimo y auditado a los reportes**: bandeja sin `contacto` ni `descripcion`; detalle y cambios de estado con `motivo` y fila en `auditoria_admin` (`reporte_ver`, `reporte_resolver`, `reporte_descartar`, más las de menores y voz de EDAD-02 y VOZ-06); casos `menor` exigen sesión elevada; ver el proyecto exige `proyecto_ver` con el id del reporte; el admin **nunca** escucha ni descarga voces | MVP | Alta | Test de integración: lectura de detalle sin auditoría imposible; admin sin sesión elevada no abre un caso `menor`; ninguna ruta devuelve la muestra |
| MOD-04 | **Avisos de derechos de autor (DMCA y equivalentes)**: agente designado publicado (y registrado ante la Oficina de Copyright si hay usuarios de EE. UU.), validación de los elementos del aviso (`dmca.elementos_completos`), retirada expedita, aviso al usuario, contra-aviso y restablecimiento en 10-14 días hábiles si no hay demanda, cierre de cuentas con N avisos válidos (contador por `objetivo.propietario_id`), mecanismo equivalente DSA art. 16 si aplica `[confirmar con abogado]`. En el MVP el procedimiento es manual sobre la colección | MVP (manual) / Post (automatización) | Media | Simulacro: aviso completo retira el video, avisa al usuario y deja plazo de contra-aviso; aviso incompleto no se tramita |
| MOD-05 | **Filtros automáticos con código de motivo**: revisión de la idea y del texto antes del guion y del guion aprobado antes de sintetizar y renderizar; el bloqueo muestra un código y permite reformular o pedir revisión humana; no se guarda el texto bloqueado en logs ni en BD, solo código e id; los bloqueos graves pueden abrir un `reportes` con `origen = filtro` | MVP (versión básica: listas y reglas) / Post (clasificador dedicado) | Alta | Corpus de textos prohibidos bloqueados; los logs no contienen el texto bloqueado |
| MOD-06 | **Medidas, apelación y autoridades**: catálogo de medidas (rechazar, retirar, bloquear voz, limitar, suspender y cerrar cuenta), revisión de decisiones por una persona distinta de quien decidió, y procedimiento escrito para notificar contenido sexual con menores a la autoridad competente (y conservar pruebas **fuera** de `reportes`, según indique el abogado); **ruta de contenido sexual con menores: congelar, no borrar** (se conservan las pruebas que la ley imponga, `reportes.retencion_legal`, y no se ejecuta la saga de borrado a ciegas hasta seguir el procedimiento escrito, doc 13 §3.5) | MVP (procedimiento escrito) / Post (herramientas) | Alta | Procedimiento revisado por el abogado; simulacro de mesa en el plan de incidentes (sección 9) |
| MOD-07 | **Retención y minimización de reportes y contranotificación**: `contacto` y `descripcion` se vacían al cerrar el caso (90 días en derechos de autor); la **contranotificación** (`reportes.contranotificacion`, <= 1500 caracteres, sin archivos de audio ni documentos de identidad) se vacía en `texto_expira_en` (cierre + 90 días), se decide por una persona en <= 10 días hábiles, no se comparte con el denunciante salvo obligación legal y por sí sola no restablece nada; el registro mínimo se borra a los 12 meses del cierre (los casos `menor` pueden requerir más por ley); sin IP, sin contenido; se cubren en el borrado de cuenta (05 §9.2) | MVP | Media | Test: tras el cierre, el recolector deja `contacto = null`; el TTL borra el registro a su `expira_en` |
| SIN-01 | **Aviso visible de contenido generado por IA** en el reproductor y las descargas, y rótulo permanente en el propio video ensamblado (no se puede quitar desde la app); los términos prohíben eliminarlo y presentar el material como grabación real (política de voz §6; AI Act art. 50 [S]) | MVP | Alta | El MP4 descargado muestra el rótulo; el reproductor lo muestra; prueba con audio sin imagen (solo metadatos, SIN-02) |
| SIN-02 | **Marca técnica legible por máquina** en todo audio y video con voz sintética: metadatos del contenedor (p. ej. `-metadata` de ffmpeg: `ai_generated=true`, generador `ferimenty`, versión del modelo TTS, fecha), **sin datos personales ni ids de usuario**, añadidos por el ensamblador y por la exportación de audio; además se conserva el hash del artefacto en `assets.sha256` mientras exista, para poder verificar el origen de un archivo sin modificar. En local, también (LOC-09) | **MVP** | Alta | `ffprobe` muestra la etiqueta en el MP4 y en el WAV/MP3 exportados; ningún campo contiene correo, usuario ni id; prueba de que el ensamblado falla si no pudo escribirla |
| SIN-03 | **Marca de agua robusta** (inaudible en el audio y resistente a recodificación) y/o credenciales de contenido firmadas (C2PA) para audio y video | **Post**; pasar a MVP si el abogado confirma que el AI Act art. 50(2) obliga desde el lanzamiento con usuarios de la UE | Media | Detector interno que reconoce el audio tras recodificar a MP3 128 kbps y recortar; pruebas de calidad con TTS |

**Fase recomendada para la marca técnica del audio sintético y por qué.** SIN-01 y SIN-02 son **MVP** porque (a) el art. 50(2) del AI Act (obligación de marcar en formato legible por máquina y detectable la salida sintética de audio, desde ago-2026 con posibles periodos de gracia en discusión; todo [S], confirmar con abogado) se dirige al *proveedor* del sistema, que es Ferimenty, y hay usuarios de la UE desde el día 1; (b) el coste es bajo: etiquetas del contenedor en el paso de ensamblado ya previsto en el pipeline y rótulo visible; (c) ya lo prometen los textos legales (términos y política de voz §6 y §3) y 09 §8.4, de modo que no tenerlo sería incumplir lo publicado. SIN-03 es **Post** porque una marca de agua inaudible robusta requiere investigación y pruebas de calidad con el TTS (Pocket) que un equipo de 1-3 personas no debe poner en el camino crítico del lanzamiento, y las etiquetas de metadatos son fáciles de borrar, por lo que el aviso visible y el hash de origen cubren el riesgo residual; se sube a MVP si el abogado confirma la obligación de robustez.

### 4.20 Registro de aceptaciones y cambios a los documentos (ACE)

Fuente funcional: doc 09 §14 y `docs/legal/` (sección de cambios a los documentos). Datos: 05 §3.20-3.22. API: 04 §6.2 (grupo Legal). Decisión previa: **sin IP**; si el abogado la exige, ver la nota de 05 §3.21.

| ID | Control | Fase | Prior. | Verificación |
|---|---|---|---|---|
| ACE-01 | **El servidor rechaza el registro sin aceptar la versión vigente exacta**: `POST /auth/register` trae `aceptaciones[{codigo, version, sha256}]` para los 8 documentos del alta (`mayoria_edad`, `terminos`, `contrato_licencia`, `uso_aceptable`, `contenido_moderacion`, `privacidad`, `politica_voz`, `cookies`); el servidor compara versión y `sha256` con el catálogo **vigente** (no con lo que diga el cliente) y, si falta uno o difiere, responde 409 `LEGAL_VERSION_STALE` (o 400 si falta la casilla 18+) **sin crear nada**. La comprobación no depende de que el correo exista (AUT-06: misma respuesta y tiempo). Las filas de `aceptaciones` y la cuenta se insertan en **una sola transacción** (o no se crea ninguna) | MVP | Crítica | Test: registro con versión antigua, hash alterado o documento omitido -> 409 y cero filas en `usuarios`, `credenciales`, `aceptaciones`; registro correcto -> 8 filas con el hash del texto servido |
| ACE-02 | **Inmutabilidad (append-only)**: la aplicación usa un usuario de Mongo con solo `find` e `insert` sobre `aceptaciones`; el trait de repositorio no expone `update` ni `delete`; la purga por vencimiento usa otro rol y otro proceso (`ferimenty_retencion`); ninguna ruta de admin modifica ni borra filas (el admin solo ve conteos agregados); `documentos_legales` publicados no se editan (solo `estado`/`retirado_en`) | MVP | Crítica | Test de permisos: `update`/`delete` con la credencial de la app falla; ninguna ruta admin las altera; intento de editar una versión publicada falla |
| ACE-03 | **Integridad**: cadena de hashes por usuario (`hash = SHA-256(hash_prev + JSON canónico)`) verificada por un trabajo semanal y al generar cada constancia; alerta si se rompe. **Opcional (Post)**: firma Ed25519 del hash de cada fila con una clave de sellado custodiada fuera de Mongo (SEC), clave pública publicada; ancla diaria del conjunto de cabezas de cadena enviada al dueño o sellada con RFC 3161 | MVP (cadena) / Post (firma y ancla) | Alta | Test: modificar o borrar una fila hace fallar `verificar_cadena`; la constancia indica la huella final |
| ACE-04 | **Hash de lo que realmente se mostró**: el texto se canonicaliza (NFC, `\n`, sin espacios finales) y el hash lo calcula la tubería de publicación y lo **recalcula** el servidor al insertar; la API sirve el texto desde el catálogo y el front envía el `sha256` recibido; no hay texto legal embebido en el front fuera del servido por la API; una versión publicada no se edita (cambio = versión nueva); publicar y retirar exigen sesión elevada y auditoría (`legal_publicar`, `legal_retirar`) | MVP | Alta | Test: hash recalculado coincide con el de la fila; publicar sin sesión elevada falla; la auditoría registra la acción |
| ACE-05 | **Constancia y acceso**: `GET /me/aceptaciones` (historial) y `GET /me/aceptaciones/constancia` (texto y PDF) solo del propio usuario (AZ); la constancia no incluye IP (no existe) y es verificable recalculando los hashes con los textos de `GET /legal/documentos/{codigo}/{version}`; la exportación del derecho de acceso (05 §9.2.7) incluye `aceptaciones.json`, `constancia.txt` y los textos aceptados | MVP (texto) / MVP-light (PDF) | Media | Test: un usuario no accede a la constancia de otro (404); la constancia coincide con la BD |
| ACE-06 | **Minimización y retención**: sin IP, sin agente de usuario y sin correo en `aceptaciones`; esquema que falla si aparecen; retención = vida de la cuenta + 5 años tras el cierre [J, abogado]; la saga de borrado (05 §9.2) inserta `cuenta_cerrada` y no borra las filas; el recolector las purga a los 5 años; la política de privacidad lo declara | MVP | Alta | Prueba de esquema; simulacro: tras borrar la cuenta las filas permanecen sin correo ni usuario y se purgan al vencer el plazo (con el reloj simulado) |
| ACE-07 | **Cambios a los documentos** (doc 09 §14.3): al publicar, el sistema exige clasificar (`menor`/`sustancial` y `afecta`); lo que afecte voz, datos o derechos o sea `sustancial` es **siempre reaceptación por clic**; plazos mínimos (menor 15 días; sustancial 30 días por defecto, nunca < 15 y entre 15 y 29 solo con motivo registrado, salvo `excepcion_inmediata` por obligación legal o seguridad, con sesión elevada); aviso por correo (COR-08) **y** banner persistente; entrada en vigor por usuario = `max(fecha global, aviso_enviado + plazo)`; registro de `aviso_enviado`, `aviso_rebotado`, `aviso_visto` y `efecto_continuidad` | MVP | Alta | Test: un cambio con plazo < 15 días (o `sustancial` < 30 sin motivo) es rechazado por el dominio; un cambio que afecta `voz` no permite `efecto_continuidad`; cada aviso deja su fila |
| ACE-08 | **Puerta de reaceptación**: pasada la entrada en vigor de un cambio con reaceptación, si el usuario no ha hecho clic, la cuenta queda en **modo restringido**: puede iniciar sesión, ver el texto, **exportar, descargar sus videos, borrar su voz y su cuenta**, pero las rutas de generar y usar voces responden `403 LEGAL_REACCEPT_REQUIRED`; nada se borra por no aceptar. Antes de la entrada en vigor, el usuario conserva el uso con la versión anterior y puede **exportar y cerrar la cuenta (borrado inmediato opcional)** sin penalización | MVP | Alta | Test: tras la fecha y sin clic, generar devuelve 403 y exportar y borrar funcionan; el clic registra `reaceptacion` con el hash vigente y levanta la restricción |
| ACE-09 | **Presupuesto de correo de avisos**: el planificador programa la campaña como outbox idempotente (`cambio_id + usuario_id + aviso_numero`), con prioridad baja y tope diario (doc 10 §4.4); métricas `aviso_legal_pendientes`, `aviso_legal_enviados`, `aviso_legal_rebotados`; alerta si a 7 días de la entrada en vigor quedan usuarios sin aviso (el plazo individual se alarga, nunca se acorta) | MVP | Media | Test de carga: 300 usuarios con tope de 100/día no desplazan a `a2f` y completan en el número de días previsto |

---

## 5. Controles diferidos y no aplicables

| Control | Veredicto | Razón o disparador |
|---|---|---|
| Balanceo de carga / alta disponibilidad del proxy | Diferido | Hay un solo VPS. Revisar con más de una instancia de `back` |
| WAF con reglas CRS en bloqueo | Diferido (PRX-09) | Detección primero; revisar tras primer ataque o más tráfico |
| Factor adicional voluntario (TOTP/WebAuthn) para usuarios | Diferido (AUT-13) | El código por correo (AUT-09) ya es obligatorio para todos desde el MVP; el factor extra es opcional; disparador: tomas de cuenta o planes de pago |
| CRL/OCSP internos de la CA | Diferido (TLS-05) | Con certificados de 24-72 h basta la caducidad corta; disparador: certificados de larga vida o más de un host |
| HSM/KMS dedicado | Diferido | Disparador: cumplimiento contractual, pagos o varios entornos |
| microVM/gVisor para render | Diferido (REN-13) | Disparador: más usuarios desconocidos o CVE de escape |
| Logs inmutables remotos | Diferido (LOG-03) | Disparador: más de un operador |
| Firma de imágenes y despliegue por digest | Diferido (SDL-05) | Disparador: más de un desarrollador |
| PCI-DSS | No aplica | No hay pagos en el MVP. Si se añaden, usar un procesador externo y revisar el alcance |
| Confidencialidad de datos médicos/financieros | No aplica | No se manejan |
| Cifrado de extremo a extremo de contenido de usuario | No aplica | El servidor debe procesar el guion |
| Verificación real de edad (documento, estimación por IA) | Diferido (DAT-10) | Disparadores de 09 §6.6. La declaración 18+ con casilla es MVP (EDAD-01) |
| Prompt injection en la idea y la indicación libre del flujo local (modo LLM anfitrión) | Diferido (PI-01, PI-02, PI-08) | Disparador: cliente MCP no confiable o web pública. La salida del LLM ya se valida por esquema y catálogo; ver [SEGURIDAD-ENTRADAS](contratos/SEGURIDAD-ENTRADAS.md#diferidos-no-se-implementan-aquí) |
| Validación de la subida de muestras de voz | Diferido (VOZ, VAL-07) | Disparador: activar la clonación (`voice_cloning_available()`); hoy solo se valida la ruta relativa de `VoiceRef::Sample` |
| Protección DDoS volumétrica | Diferido | Disparador: primer ataque o crecimiento. Considerar proveedor/CDN |

---

## 6. Fases y orden

Orden por dependencias, sin duraciones.

**Fase 1 - Perímetro, TLS, identidad y secretos (bloquea el lanzamiento)**
TLS-01..TLS-10, DOC-02, DOC-03, DOC-05, DOC-06, SEC-01..03, PRX-01..06, PRX-08, AUT-01..09, AUT-11, AUT-12, ADM-01..08, ADM-11, AZ-01..06, PER-02, PER-03.

**Fase 2 - Procesamiento IA y datos (bloquea el lanzamiento)**
REN-01..12, PI-01..07, IPC-01..07, VOZ-01..13, ACE-01, ACE-02, ACE-03 (cadena), ACE-04..09, EDAD-01, EDAD-02, EDAD-04, MOD-01..MOD-07, SIN-01, SIN-02, VAL-01..08, COR-01..03, COR-05, COR-07, COR-08, CUO-01..07, DOC-01, DOC-04, SEC-05.

**Fase 3 - Visibilidad, resiliencia y procesos (bloquea el lanzamiento en su versión mínima)**
LOG-01, LOG-02, LOG-04, LOG-05, DAT-01..09, SDL-01..04, SDL-06..09, PER-01, PER-04, PER-05, plan de incidentes (sección 9).

**Fase 4 - Después del MVP**
AUT-10, AUT-13, ADM-09, ADM-10, ADM-12, REN-13, PI-08, IPC-08, IPC-09, DOC-07, VOZ-04 (detección de famosos), SIN-03 (marca de agua robusta / C2PA), EDAD-03, COR-04 (anuncios), COR-06, SEC-04, TLS-05 (CRL/OCSP), DOC-08, DOC-09, PRX-09, LOG-03 (remoto), LOG-06, SDL-05, DAT-10, SDL-07 (externa).

---

## 7. Errores comunes de este caso (a evitar)

1. Confiar en que "el LLM no escribiría un `<script>`": la salida del LLM es entrada hostil, siempre.
2. Renderizar con `file://` o con la raíz del proyecto montada: Chromium puede leer ficheros locales y exfiltrar por `<img>` o CSS.
3. Dar al contenedor de render una red "interna" que sí llega al `back` o a Mongo: el SSRF alcanza datos.
4. Devolver `403` en rutas admin o un campo `role` en el login: delata la existencia del rol.
5. Distinguir tiempos (hash solo cuando el usuario existe) o mensajes ("correo no registrado").
6. Un único token compartido para todos los workers, sin caducidad: un token o certificado filtrado compromete todo.
7. Dejar `/media` público o con ids secuenciales (ya señalado en doc 01 §8).
8. Guardar la muestra de voz "por si acaso" sin consentimiento ni borrado.
9. Confiar en `X-Forwarded-For` del cliente para el rate limit.
10. Montar el socket de Docker en un contenedor "de administración".
11. Registrar el guion o el correo completos en los logs.
12. Aceptar `complete` de un worker sin verificar que el job y el lease son suyos.
13. Dejar "HTTP interno por ser red privada" o un `skip_verify`/`insecure` "temporal": la red Docker no es una frontera de confianza.
14. mTLS "opcional" o solo en producción: el desarrollo y las pruebas deben usar los mismos caminos.
15. Guardar la clave raíz de la CA en el VPS, o dar certificados de meses o años a los servicios.
16. Registrar el código de un solo uso (o el correo con él) en logs, o dejar que el login "funcione sin paso 2" si falla la API de correo.
17. Distinguir al admin por el formulario del paso 2 (otra longitud, otra etiqueta, otra pantalla).

---

## 8. Seguridad del admin: criterios de aceptación específicos

Antes de lanzar, estas pruebas deben pasar de forma automatizada (SDL-06):

1. **Indistinguibilidad de login**: para los cuatro casos (usuario normal ok, admin ok con paso 2 y factor extra, usuario inexistente, contraseña errónea) la forma de las respuestas de **ambos pasos**, los códigos y la distribución de tiempos no permiten identificar el rol ni la existencia de la cuenta; el formulario del paso 2 es idéntico para todos.
2. **Descubrimiento de rutas**: ningún diccionario de rutas admin conocido da una respuesta distinta de la de cualquier ruta aleatoria.
3. **Escalada**: ninguna manipulación de cookie, cabecera, cuerpo o parámetro concede el rol.
4. **Sin factor extra, sin admin**: contraseña correcta y código del correo de un admin, sin el factor extra, no abren sesión admin ni revelan nada.
5. **Artefactos públicos**: el bundle, los mapas, `robots.txt`, `sitemap.xml` y las respuestas de error no contienen referencias a administración.
6. **Auditoría**: toda acción admin y todo login admin quedan registrados y alertados.

---

## 9. Plan de respuesta a incidentes (mínimo viable)

**Roles** (equipo pequeño): responsable de incidente (decide), responsable técnico (contiene y recupera), responsable de comunicación (usuarios y autoridad). Pueden ser la misma persona en el MVP, con un suplente designado.

**Fases**
1. **Detección**: alertas (LOG-04), reportes de usuarios (PER-05), revisión de auditoría.
2. **Clasificación**: severidad (S1 compromiso de admin, de secretos o fuga de datos; S2 abuso masivo o caída parcial; S3 incidente aislado). Registrar hora, evidencia y decisiones.
3. **Contención** (acciones listas y ensayadas):
   - Revocar sesiones (todas o de una cuenta) y forzar cambio de contraseña.
   - Revocar credenciales de worker y suspender la cola (interruptor de "pausar admisión").
   - Rotar secretos (BD, API de correo, firma de sesión, HMAC de códigos) con el procedimiento SEC-04 y, si procede, la intermedia de la CA (TLS-05).
   - Aislar contenedor (parar `render`, cortar red) y conservar su imagen para análisis.
   - Bloquear IP/rangos en el proxy; activar modo de mantenimiento.
4. **Erradicación y recuperación**: reconstruir imágenes desde fuente limpia, restaurar backup verificado (DAT-02), revisar integridad, volver al servicio gradualmente.
5. **Notificación**: si hay datos personales afectados, evaluar la obligación de notificar a la autoridad de protección de datos en **72 h** y a los afectados si hay alto riesgo (DAT-07); informar a proveedores afectados (correo, VPS).
6. **Lecciones aprendidas**: informe sin culpables, causa raíz, controles nuevos o corregidos, caso añadido al corpus de regresión (PI-08/SDL-06).

**Escenarios específicos para ensayar (mesa de trabajo)**
- Un HTML hostil logra salir del sandbox o se detectan peticiones de red desde `render`.
- Se filtra el token o el certificado de un worker, o se compromete un contenedor de IA.
- Se filtra la clave de la CA intermedia (revocación, rotación de emergencia y reemisión de todas las hojas) o caducan los certificados internos.
- El proveedor de correo cae o entrega tarde los códigos de acceso (el login falla cerrado; comunicación a usuarios).
- Se detecta una voz clonada de una persona sin su consentimiento (bloqueo automático de la voz, retención de videos, contranotificación, conservación de evidencias, respuesta al afectado).
- Se detecta un menor (suspensión inmediata, verificación en <= 24 h, borrado sin gracia, bloqueo del correo; doc 13 §3).
- Cuenta admin con intentos de A2F fallidos o sesión admin robada.
- Ola de registros falsos o inundación de la cola.
- El dominio de correo cae en listas de spam.

Contactos y accesos de emergencia (proveedor VPS, DNS, correo, CA interna) y el árbol de decisión se guardan **fuera** del VPS.

---

## 10. Riesgos residuales aceptados (revisar con el tiempo)

- Chromium es un componente grande: un 0-day de escape no se elimina, solo se acota (sin red, sin privilegios, efímero). Mitigación Post: REN-13.
- Prompt injection no se elimina; se contiene con salida estructurada y validación.
- Un solo VPS: un contenedor de IA comprometido puede ver los jobs que reclame; el modelo pull, mTLS por identidad, redes internas y mínimo dato por job limitan el daño.
- El código por correo es tan fuerte como el buzón del usuario (AUT-09): se acepta para usuarios normales (límite de intentos, caducidad corta, avisos) y se refuerza solo para el admin (ADM-05).
- La CA interna es un punto crítico: su compromiso permite emitir identidades válidas; se limita con raíz offline, intermedia rotable, certificados de 24-72 h y alertas (TLS-02..TLS-05).
- La indistinguibilidad del admin es frente a observadores externos; un robo de sesión admin o del dispositivo del admin sigue siendo posible.
- La detección de deepfake de voz es imperfecta; se confía en consentimiento, trazabilidad, límites y denuncia.

---

## 11. Checklist de seguimiento

Actualizar el estado con evidencia. Un control solo pasa a `[x]` cuando se cumple su criterio de verificación (sección 4). Para marcar la fase, usar la columna MVP/Post.

### Fase 1 - Perímetro, TLS, identidad y secretos

**TLS y CA interna**
- [ ] TLS-01 Ningún enlace en claro, interno ni externo (MVP, Crítica)
- [ ] TLS-02 CA interna: raíz offline, intermedia en `pki`, procedimiento documentado (MVP, Crítica)
- [ ] TLS-03 Certificado por servicio de 24-72 h con renovación y recarga automáticas (MVP, Crítica)
- [ ] TLS-04 mTLS obligatorio con autorización por identidad, sin `skip_verify` (MVP, Crítica)
- [ ] TLS-05 Rotación y revocación ensayadas; CRL/OCSP interno (MVP hoja e intermedia; Post CRL/OCSP) (Alta)
- [ ] TLS-06 Verificación TLS en CI: pruebas negativas, linter, escáner del proxy (MVP, Alta)
- [ ] TLS-07 TLS público por ACME/Let's Encrypt en el proxy, con alerta de caducidad (MVP, Crítica)
- [ ] TLS-08 API de correo y almacenamiento externo solo por HTTPS verificado (MVP, Alta)
- [ ] TLS-09 MongoDB con `requireTLS` y certificado de cliente (MVP, Crítica)
- [ ] TLS-10 Operación y desarrollo sin atajos en claro (MVP, Media)

**Autenticación**
- [ ] AUT-01 Argon2id con parámetros calibrados y rehash (MVP, Crítica)
- [ ] AUT-02 Política de contraseña y lista de filtradas (MVP, Alta)
- [ ] AUT-03 Sesiones opacas, cookie `__Host-`, caducidades, anti-fijación (MVP, Crítica)
- [ ] AUT-04 Revocación de sesiones al cambiar credenciales / logout (MVP, Alta)
- [ ] AUT-05 Verificación de correo con token de un solo uso (MVP, Alta)
- [ ] AUT-06 Anti-enumeración y tiempos similares (MVP, Alta)
- [ ] AUT-07 Bloqueo progresivo por cuenta/IP/par (MVP, Alta)
- [ ] AUT-08 Recuperación de contraseña y avisos por correo (MVP, Alta)
- [ ] AUT-09 A2F por código de un solo uso enviado al correo, igual para todos (MVP, Crítica)
- [ ] AUT-10 Detección de credential stuffing (Post, Media)
- [ ] AUT-13 Factor adicional voluntario TOTP/WebAuthn (Post, Media)
- [ ] AUT-11 Protección CSRF (MVP, Alta)
- [ ] AUT-12 CORS cerrado (MVP, Media)

**Rol admin invisible**
- [ ] ADM-01 Un solo login, sin rastro de admin en el front (MVP, Crítica)
- [ ] ADM-02 Respuesta de login uniforme (MVP, Crítica)
- [ ] ADM-03 Tiempos constantes (MVP, Alta)
- [ ] ADM-04 Rol solo en servidor, autorización por petición (MVP, Crítica)
- [ ] ADM-05 Factor extra invisible del admin dentro del mismo paso 2 (MVP, Crítica)
- [ ] ADM-06 UI admin opaca y servida solo a admin (MVP, Alta)
- [ ] ADM-07 404 uniforme en endpoints admin (MVP, Alta)
- [ ] ADM-08 Alta/baja de admin fuera de banda y auditada (MVP, Alta)
- [ ] ADM-09 Step-up y sesión admin corta (Post; MVP: caducidad corta) (Alta)
- [ ] ADM-10 Restricción opcional por red/IP/VPN (Post, Media)
- [ ] ADM-11 Alertas de actividad admin (MVP, Alta)
- [ ] ADM-12 Permisos granulares de admin (Post, Media)

**Autorización**
- [ ] AZ-01 `owner_id` en toda consulta (MVP, Crítica)
- [ ] AZ-02 IDs no secuenciales y rutas de disco seguras (MVP, Alta)
- [ ] AZ-03 Descargas autenticadas o URLs firmadas (MVP, Alta)
- [ ] AZ-04 Denegar por defecto y política declarada por ruta (MVP, Alta)
- [ ] AZ-05 DTOs estrictos, sin mass assignment (MVP, Alta)
- [ ] AZ-06 `/internal/*` inaccesible desde el proxy público (MVP, Crítica)

**Proxy**
- [ ] PRX-01 TLS, HSTS, redirección (MVP, Alta)
- [ ] PRX-02 Límites de body, cabeceras y timeouts (MVP, Alta)
- [ ] PRX-03 Cabeceras de seguridad y CSP del front (MVP, Alta)
- [ ] PRX-04 Rate limit por IP y por cuenta, cubos separados (MVP, Crítica)
- [ ] PRX-05 `X-Forwarded-For` controlado por el proxy (MVP, Alta)
- [ ] PRX-06 Filtrado de métodos/rutas y normalización (MVP, Alta)
- [ ] PRX-07 Sin listados ni sourcemaps (MVP, Media)
- [ ] PRX-08 404 uniforme (MVP, Alta)
- [ ] PRX-09 WAF y protección DDoS (Post, Media)

**Docker, VPS y secretos (parte base)**
- [ ] DOC-02 Usuario no root, read-only, cap-drop, no-new-privileges, sin docker.sock (MVP, Crítica)
- [ ] DOC-03 Redes internas segmentadas, solo el proxy publica puertos (MVP, Crítica)
- [ ] DOC-05 Hardening del VPS (SSH, firewall, parches) (MVP, Alta)
- [ ] DOC-06 MongoDB con auth, sin puerto publicado (MVP, Crítica)
- [ ] SEC-01 Sin secretos en repo/imagen/logs, escaneo en CI (MVP, Crítica)
- [ ] SEC-02 Almacén de secretos básico (MVP, Alta)
- [ ] SEC-03 Secretos por entorno y mínimo privilegio en BD (MVP, Alta)
- [ ] PER-02 A2F en cuentas de infraestructura (MVP, Crítica)
- [ ] PER-03 Seguridad del dominio y DNS (MVP, Alta)

### Fase 2 - Procesamiento IA y datos

**Renderizador**
- [ ] REN-01 Contenedor sin red ni metadatos (MVP, Crítica)
- [ ] REN-02 Usuario sin privilegios, read-only, tmpfs (MVP, Crítica)
- [ ] REN-03 Caps mínimas, seccomp, no-new-privileges, decisión sobre sandbox de Chromium (MVP, Crítica)
- [~] REN-04 JavaScript desactivado (MVP, Crítica). Flujo local: JS solo por hash en la CSP; ver ENT-2 en [SEGURIDAD-ENTRADAS](contratos/SEGURIDAD-ENTRADAS.md)
- [~] REN-05 CSP estricta en el HTML renderizado (MVP, Crítica). Hecha en el compilador de escenas (`csp.rs`); falta `frame-ancestors` (no aplica a `<meta>`) y el contenedor
- [ ] REN-06 Validador de allowlist de etiquetas/atributos con corpus hostil (MVP, Crítica)
- [ ] REN-07 Saneado de CSS (MVP, Alta)
- [~] REN-08 Sin lectura de archivos locales; interceptación de peticiones (MVP, Crítica). Bandera quitada y comprobado con Chromium real; falta registrar peticiones bloqueadas
- [ ] REN-09 Límites de tiempo, memoria, DOM; destrucción del contenedor (MVP, Alta)
- [ ] REN-10 Verificación del PNG de salida (MVP, Alta)
- [ ] REN-11 Aislamiento de red del render (MVP, Alta)
- [ ] REN-12 Chromium con versión fijada y parches (MVP, Alta)
- [ ] REN-13 microVM / runtime reforzado (Post, Media)

**Prompt injection**
- [ ] PI-01 Separación instrucciones/datos, delimitadores aleatorios (MVP, Alta)
- [ ] PI-02 Salida estructurada (spec JSON) y plantillas (MVP, Crítica)
- [ ] PI-03 LLM sin herramientas ni red (MVP, Crítica)
- [ ] PI-04 Sin contexto cruzado entre usuarios (MVP, Alta)
- [ ] PI-05 Límites de tokens y reintentos (MVP, Alta)
- [ ] PI-06 Moderación del guion (MVP simple, Post clasificador) (Media)
- [ ] PI-07 Sin fuga del prompt ni de secretos (MVP, Media)
- [ ] PI-08 Corpus de regresión en CI (Post, Media)

**Canal app <-> workers**
- [ ] IPC-01 mTLS obligatorio back <-> worker (MVP, Crítica)
- [ ] IPC-02 Credencial propia por worker: certificado de corta vida + token rotable (MVP, Crítica)
- [ ] IPC-03 Autorización por capacidad en servidor (MVP, Alta)
- [ ] IPC-04 Mínimo dato al worker y borrado posterior (MVP, Alta)
- [ ] IPC-05 Firma, nonce y ventana anti-replay; `complete` idempotente (MVP, Alta)
- [ ] IPC-06 Validación estricta de resultados; el back no confía en el worker (MVP, Crítica)
- [ ] IPC-07 Leases, heartbeat, suspensión de workers anómalos (MVP, Media)
- [ ] IPC-08 Alertas y rotación de credenciales de worker (Post, Media)
- [ ] IPC-09 Hostname y restricción de `/internal/*` si hay un worker en otro host (Post, Media)

**Voz clonada**
- [ ] VOZ-01 Consentimiento registrado (MVP; frase de verificación Post) (Crítica)
- [ ] VOZ-02 Validación y re-codificación del audio (MVP, Crítica)
- [ ] VOZ-03 Procesado aislado sin red (MVP, Alta)
- [ ] VOZ-04 Antiabuso: términos, límite, aviso, denuncia (MVP); detección de famosos (Post) (Alta)
- [ ] VOZ-05 Cifrado por archivo, retención mínima y borrado criptográfico (MVP, Alta)
- [ ] VOZ-06 Auditoría de voces (MVP, Media)
- [ ] VOZ-07 Base legal y DPIA de la voz (MVP, Alta)
- [ ] VOZ-08 Tope de 3 voces en servidor y rate limit de subidas (MVP, Alta)
- [ ] VOZ-09 Señal de muestra repetida entre cuentas (MVP, Media)
- [ ] VOZ-10 Denuncia, bloqueo automático y retirada de voz; retención de videos y contranotificación (MVP, Alta)
- [ ] VOZ-13 Voces incluidas: catálogo, atribución, fuera del tope y de la saga de cuenta (MVP, Media)
- [ ] VOZ-11 Texto de atestación versionado e inmutable (MVP, Alta)
- [ ] VOZ-12 Aviso de prohibición junto al botón de subir (MVP, Media)

**Aceptaciones y cambios a los documentos**
- [ ] ACE-01 Registro rechazado sin la versión vigente exacta de cada documento (MVP, Crítica)
- [ ] ACE-02 `aceptaciones` append-only por permisos (MVP, Crítica)
- [ ] ACE-03 Cadena de hashes (MVP, Alta); firma y ancla diaria (Post)
- [ ] ACE-04 Hash del texto mostrado y catálogo inmutable (MVP, Alta)
- [ ] ACE-05 Constancia, historial y exportación (MVP, Media)
- [ ] ACE-06 Sin IP; retención vida + 5 años tras el cierre [J] (MVP, Alta)
- [ ] ACE-07 Clasificación de cambios, plazos, aviso por correo y banner (MVP, Alta)
- [ ] ACE-08 Puerta de reaceptación y modo restringido (MVP, Alta)
- [ ] ACE-09 Presupuesto y escalonado de correos de aviso (MVP, Media)
- [ ] COR-08 Correo `aviso_legal` sin enlace de aceptación (MVP, Media)

**Edad, moderación y contenido sintético**
- [ ] EDAD-01 Puerta de edad 18+ por declaración, sin fecha de nacimiento (MVP, Crítica)
- [ ] EDAD-02 Suspensión inmediata, verificación <= 24 h (tope 72 h) y baja sin gracia ante indicios de menor (MVP, Alta)
- [ ] EDAD-04 Lista de bloqueo de re-registro por HMAC con pepper, 24 meses y reaplicada tras restaurar (MVP, Alta)
- [ ] Simulacros de doc 13 §14: menor detectado, denuncia de voz con bloqueo automático, contranotificación y restauración de backup con lápidas y bloqueos (MVP, Alta)
- [ ] EDAD-03 Disparadores de reevaluación de edad (Post, Media)
- [ ] MOD-01 Canal de denuncias `/reportar` y colección `reportes` (MVP, Alta)
- [ ] MOD-02 Triage y plazos objetivo; bloqueo automático de voz (MVP, Alta)
- [ ] MOD-03 Acceso admin mínimo y auditado a reportes (MVP, Alta)
- [ ] MOD-04 Avisos de derechos de autor / DMCA (MVP manual, Media)
- [ ] MOD-05 Filtros automáticos con código de motivo (MVP básico, Alta)
- [ ] MOD-06 Medidas, apelación y procedimiento ante autoridades (MVP, Alta)
- [ ] MOD-07 Retención y minimización de reportes (MVP, Media)
- [ ] SIN-01 Aviso visible de contenido generado por IA (MVP, Alta)
- [ ] SIN-02 Marca técnica de metadatos en audio y video sintéticos (MVP, Alta)
- [ ] SIN-03 Marca de agua robusta / C2PA (Post, Media)

**Entradas, correo y cuotas**
- [~] VAL-01 Validación por esquema y límites de cuerpo (MVP, Crítica). Flujo local: ENT-1; faltan los DTO de cuentas
- [ ] VAL-02 Normalización de usuario y correo (MVP, Media)
- [ ] VAL-03 Defensa contra inyección NoSQL (MVP, Crítica)
- [~] VAL-04 Escape por contexto en el front (MVP, Alta). Flujo local: `front/tests/security.mjs`; faltan las pantallas de cuenta
- [~] VAL-05 Saneado del guion como dato no confiable (MVP, Alta). Flujo local: ENT-1 (control, bidi, NFC, límites)
- [ ] VAL-06 Cabeceras y CSP del front (MVP, Alta)
- [ ] VAL-08 Errores genéricos al cliente (MVP, Media)
- [ ] COR-01 SPF, DKIM, DMARC y API de correo solo por HTTPS verificado (MVP, Alta)
- [ ] COR-02 Sin relay ni inyección de cabeceras (MVP, Crítica)
- [ ] COR-03 Límites de envío (MVP, Alta)
- [ ] COR-04 Anuncios con baja y canal separado (transaccionales MVP; anuncios Post) (Media)
- [ ] COR-05 Enlaces desde host de configuración (MVP, Alta)
- [ ] COR-06 Rebotes y quejas (Post, Baja)
- [ ] COR-07 Correo de códigos de acceso: mínimo, sin logs, falla cerrado (MVP, Crítica)
- [ ] CUO-01 Cuotas blandas/duras, concurrencia y cola justa (MVP, Crítica)
- [ ] CUO-02 Fricción en el registro (MVP, Alta)
- [ ] CUO-03 Admisión global y topes de cola (MVP, Alta)
- [ ] CUO-04 Créditos de cómputo y suspensión de cuentas (MVP; alertas Post) (Alta)
- [ ] CUO-05 Cuota de almacenamiento y retención (MVP, Media)
- [ ] CUO-06 Topes de gasto de terceros (MVP, Media)
- [ ] CUO-07 Términos de uso razonable (MVP, Media)
- [ ] DOC-01 Imágenes mínimas, fijadas y escaneadas (MVP, Alta)
- [ ] DOC-04 Límites de recursos, healthchecks (MVP, Alta)
- [ ] DOC-07 Lista de comprobación para un worker en otro host (Post, Media)
- [ ] DOC-08 Calendario de actualización de imágenes (Post, Media)
- [ ] DOC-09 Render en host/VM separado (Post, Media)
- [ ] SEC-04 Rotación programada de secretos (Post, Media)
- [ ] SEC-05 Credenciales de workers por secrets/tmpfs y limpieza por job (MVP, Alta)

### Fase 3 - Visibilidad, resiliencia y procesos

- [ ] LOG-01 Logs sin datos sensibles (MVP, Crítica)
- [ ] LOG-02 Auditoría de eventos de seguridad (MVP, Alta)
- [ ] LOG-03 Auditoría append-only; remota e inmutable (MVP local / Post remoto) (Media)
- [ ] LOG-04 Alertas básicas (MVP, Alta)
- [ ] LOG-05 NTP en todos los hosts y workers (MVP, Media)
- [ ] LOG-06 Panel de seguridad para admin (Post, Baja)
- [ ] DAT-01 Backups cifrados fuera del VPS (MVP, Alta)
- [ ] DAT-02 Prueba de restauración (MVP una vez; periódica Post) (Alta)
- [ ] DAT-03 Cifrado en reposo, incluidas las voces (MVP, Alta)
- [ ] DAT-04 Minimización de datos (MVP, Alta)
- [ ] DAT-05 Exportación y borrado de cuenta (MVP, Alta)
- [ ] DAT-06 Privacidad, términos y encargados (MVP, Alta)
- [ ] DAT-07 Procedimiento de notificación de brechas (MVP, Alta)
- [ ] DAT-08 Retención y borrado de temporales (MVP, Media)
- [ ] DAT-09 Registro de tratamientos y DPIA corta (MVP, Media)
- [ ] DAT-10 Verificación real de edad / consentimiento parental (Post, Media)
- [ ] SDL-01 `cargo audit` y `cargo deny` en CI, `--locked` (MVP, Alta)
- [ ] SDL-02 SBOM por release (MVP, Media)
- [ ] SDL-03 CI/CD con revisión, clippy, escaneos, `forbid(unsafe_code)` (MVP, Alta)
- [ ] SDL-04 Cadena de suministro: checksums de modelos, licencias, TwIL-8B bloqueado (MVP, Alta)
- [ ] SDL-05 Imágenes firmadas y despliegue por digest (Post, Media)
- [ ] SDL-06 Pruebas de seguridad automatizadas (MVP, Alta)
- [ ] SDL-07 Revisión previa al lanzamiento (autorevisión MVP; externa Post) (Alta)
- [ ] SDL-08 Gestión de vulnerabilidades y SLA de parcheo (MVP, Media)
- [ ] SDL-09 Entornos separados, sin datos reales en desarrollo (MVP, Media)
- [ ] PER-01 Inventario y revisión de accesos (MVP, Alta)
- [ ] PER-04 Seguridad de equipos de trabajo y de la Mac de desarrollo (MVP, Media)
- [ ] PER-05 Procedimiento de denuncias y soporte (MVP, Media)
- [ ] IR-01 Plan de respuesta a incidentes escrito, roles y contactos fuera del VPS (MVP, Alta)
- [ ] IR-02 Interruptores de contención ensayados (revocar sesiones/workers, pausar cola, rotar secretos) (MVP, Alta)
- [ ] IR-03 Mesa de trabajo de los escenarios de la sección 9 (MVP una vez, Post periódica) (Media)

### Criterios de salida del MVP (todo lo siguiente debe estar en `[x]`)

- [ ] Todos los controles marcados MVP de prioridad Crítica.
- [ ] Puerta de edad (EDAD-01), registro de aceptaciones (ACE-01, ACE-02), atestación de voz por subida (VOZ-01), canal de denuncias (MOD-01) y marca de contenido sintético (SIN-01, SIN-02) activos antes de abrir el registro.
- [ ] Pruebas negativas de TLS/mTLS (TLS-06) y rotación de certificados ensayada (TLS-05) pasan en CI.
- [ ] Todos los controles MVP de prioridad Alta, o excepción documentada y aprobada con fecha de revisión.
- [ ] Las pruebas de la sección 8 (admin) pasan en CI.
- [ ] Corpus hostil del renderizador (REN-06/07/08) pasa y el test de red del contenedor (REN-01) confirma cero salidas.
- [ ] Restauración de backup probada (DAT-02).
- [ ] Autorevisión final firmada con este documento (SDL-07).

---

## 12. Seguimiento tras la aprobación

- Al avanzar, actualizar los estados en la sección 11 y anotar la evidencia (enlace a la prueba, captura o commit) junto a cada control; sin evidencia queda en `[~]`.
- Revisar los disparadores de la sección 5 cuando cambien: número de instancias, usuarios, planes de pago, nuevos workers de terceros, nuevos tipos de datos.
- Actualizar el modelo de amenazas (sección 3) ante cambios de arquitectura (doc 04), de modelo de datos (doc 05) o de política de "sin límite" (doc 03 §7).
- Dependencias con otros documentos: 04 (arquitectura hexagonal y despliegue Docker: aplicar DOC, REN y TLS; §1.2 es el diseño de la CA), 05 (modelo de datos: campos `owner_id`, consentimiento de voz sin IP, `terminos.mayoria_declarada`, colección `reportes`, auditoría, códigos de acceso), 07 (front: login de dos pasos, ADM-01, ADM-06, VAL-04, PRX-03).

---

## 13. Mapeo breve con marcos de referencia

Orientativo, no es una certificación: OWASP ASVS (autenticación, sesiones, validación, API), OWASP Top 10 y API Top 10 (IDOR, mass assignment, consumo de recursos), OWASP Top 10 para aplicaciones con LLM (prompt injection, manejo inseguro de salida, DoS por consumo), CIS Docker Benchmark (DOC), GDPR (DAT, VOZ-07, sección 9).

---

## 14. Preguntas abiertas

1. Proveedor de VPS y de correo (API HTTPS) elegidos (afecta a controles de red, DNS, entregabilidad y COR-07).
2. Tamaño real del equipo y número de admins previstos (ADM-09/10/12).
3. Política de retención final de videos, voces y logs (doc 05).
4. Si algún día habrá workers en otro host y si serán de terceros o propios (IPC-02/04/09: con terceros, la muestra de voz no debería salir del VPS).
5. Confirmar la decisión 18+ para el MVP (09 §5; EDAD-01) y si habrá pagos más adelante (DAT-10, PCI).
6. Dónde se guarda y quién custodia la clave raíz de la CA interna y la copia de `pki-data` (TLS-02), y quién atiende las alertas de caducidad.
