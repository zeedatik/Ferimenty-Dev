# 05 - Modelo de datos MongoDB de Ferimenty

> **Estado a 2026-11-25.** Es el diseño de datos de la web y de Cloud, no del núcleo local: el modo local guarda cada proyecto como JSON en SQLite sin migraciones de esquema. Del lado de Cloud existen el adaptador `ferimenty-cloud-adapter-mongo` (trait `DocStore` con transacciones; su conformidad pasó contra un Mongo local de un miembro, [X3](../deploy/cloud/README.md)) y los esquemas de [C1](contratos/cloud-mongo-schemas/) (`python3 -I docs/contratos/cloud-mongo-schemas/check_schemas.py`: 29 colecciones, 36 ejemplos válidos y 137 inválidos, 0 fallos el 2026-11-25). Los diagramas Mermaid se renderizaron sin errores el 2026-11-25; las colecciones del servicio de IA y de la cola `jobs` siguen sin implementar.

> Alcance: solo documentación. Define colecciones, campos, índices, validación, atomicidad, retención/borrado, backups, migraciones y el crate Rust que los implementa. Parte de `01-analisis-storyforge.md` (entidades, estados, §6.4 persistencia Mongo), `02-playbook-escenas-png.md` (spec JSON de escena, §6.2) y `03-vps-modelos-y-capacidad.md` (cola, leases, workers "pull", cuotas blandas, créditos).
> Marcas: **[D]** decisión propuesta en este documento; **[E]** estimación a validar con los benchmarks (doc 08). Lo que toca autenticación (hash, JWT, CSRF, rate limit) se detalla en el doc 06; aquí solo se fija el modelo de datos que lo soporta.

---

## 0. Principios y decisiones de base

1. **Datos personales mínimos [D]**: del usuario solo se guardan **correo** y **nombre de usuario**, más el hash de la contraseña y los datos internos de la aplicación (rol, estado, preferencias, contadores). No hay nombre real, teléfono, fecha de nacimiento, dirección, IP persistente ni huella de dispositivo. La política 18+ (doc 09 §5) se acredita solo con un booleano de cumplimiento (`terminos.mayoria_declarada`), no con la edad ni la fecha de nacimiento. Detalle en §10.
2. **Una sola base, una sola réplica**: MongoDB 7 o 8 como **replica set de un nodo** (`--replSet rs0`) en el contenedor `mongo` (doc 03 §5). No es para alta disponibilidad: es para habilitar **transacciones**, `change streams` opcionales y `mongodump --oplog` consistente. Un nodo con `wiredTigerCacheSizeGB` 0.75-1 [E].
3. **Esquema flexible pero validado**: cada colección tiene validador `$jsonSchema` (`validationLevel: strict`, `validationAction: error`) y el dominio Rust valida de nuevo (defensa en profundidad). La spec de escena (doc 02 §6.2) se valida a fondo en Rust con `jsonschema`; en Mongo solo su forma general.
4. **Incrustar lo que nace y muere junto y es acotado; referenciar lo demás**: proyecto + configuración (incrustado), guion con sus versiones (incrustado, <= 20), escenas (colección aparte: hasta 30 por video, se editan una a una, se regeneran con trabajos concurrentes).
5. **Todo dato de usuario cuelga de `propietario_id`** (desnormalizado en cada colección hija). Así la autorización, los listados y el derecho al olvido no necesitan joins.
6. **Archivos fuera de Mongo** (§4): Mongo guarda referencias y metadatos; los bytes viven en un volumen del contenedor `back`.
7. **Idempotencia y concurrencia por operaciones atómicas de un documento** (`findOneAndUpdate` con filtro de estado y actualización con pipeline), no por locks en memoria (corrige los lost-updates del original, doc 01 §6.4 y §8 punto 6).
8. **Nada se borra por TTL si tiene archivos asociados**: el TTL solo borra documentos sin efecto lateral; lo demás pasa por un recolector (§9).

## 1. Convenciones

| Tema | Convención |
|---|---|
| Nombres | Colecciones y campos en español, `snake_case`, plural las colecciones (`usuarios`, `proyectos`). Sin acentos ni eñes en identificadores (`anuncios`, `auditoria_admin`, `contrasena`). |
| `_id` | `ObjectId` salvo `ajustes` y `migraciones` (cadena legible). El slug del proyecto del original (doc 01 §2.1) se descarta: se usa `_id` y `nombre` libre. |
| Fechas | BSON `Date` en UTC. Sufijo `_en` (`creado_en`, `expira_en`). Duraciones en segundos (`double`) con sufijo `_seg`. |
| Referencias | `<entidad>_id` (`usuario_id`, `proyecto_id`). `propietario_id` = `usuario_id` del dueño. |
| Enumeraciones | Cadenas en minúsculas sin acentos, `snake_case`; el catálogo vive en el dominio Rust y se replica en el validador. |
| Versionado de esquema | Cada documento raíz lleva `v` (entero, versión del esquema del documento; §12). |
| Borrado | Borrado lógico (`borrado: true`, `borrado_en`) solo en `proyectos` (papelera 7 días). Resto: borrado físico. |
| Concurrencia optimista | `rev` (entero) en `proyectos` y `escenas`: las ediciones del usuario usan `filter {_id, rev}` + `$inc rev`; si no coincide, 409. Las etapas del pipeline escriben campos concretos con `$set`, sin tocar `rev` salvo que cambien contenido editable. |
| Texto del usuario | Límite de longitud en validador (idea <= 2000, nombre <= 120, texto de guion <= 20 000 caracteres). |
| Ejemplos | JSON con **Extended JSON relajado**: `{"$oid":"..."}` y `{"$date":"..."}`. |

## 2. Mapa de colecciones y diagrama ER

| # | Colección | Para qué | Crece con | Datos personales |
|---|---|---|---|---|
| 1 | `usuarios` | Cuenta: correo, usuario, rol, estado | usuarios | **Sí** (correo, usuario) |
| 2 | `credenciales` | Hash de contraseña y contadores de bloqueo | usuarios | Hash (sensible, no PII directa) |
| 3 | `sesiones` | Sesiones con refresh token rotatorio | logins activos | Mínimo (UA grueso) |
| 4 | `tokens_verificacion` | Códigos de acceso (A2F por correo en cada login), verificar correo, recuperar contraseña, cambiar correo | solicitudes (efímero) | Correo destino (cambio) |
| 5 | `proyectos` | Raíz de agregado de un video | videos | Contenido del usuario |
| 6 | `guiones` | Versiones del guion y su crítica | videos x iteraciones | Contenido del usuario |
| 7 | `escenas` | Una escena = un "nodo" del código original (doc 01), con spec JSON | videos x 30 | Contenido |
| 8 | `escena_versiones` | Historia de spec + HTML generado por escena | regeneraciones | Contenido |
| 9 | `assets` | Referencias a archivos (PNG, audio, MP4, ASS) | escenas x capas | Contenido |
| 10 | `voces_referencia` | Catálogo de voces: `propia` (muestras del usuario para clonar) e `incluida` (2 voces gratis del sistema) | pocas por usuario + 2 del sistema | `propia`: **sí, sensible** (voz); `incluida`: no |
| 11 | `trabajos` | Cola con leases | etapas | No |
| 12 | `eventos_progreso` | Progreso para SSE | eventos (efímero) | No |
| 13 | `workers` | Workers registrados (contenedores del VPS; el contrato admite otro host algún día) | pocos | No |
| 14 | `anuncios` | Avisos globales | pocos | No |
| 15 | `anuncios_descartes` | Qué anuncios cerró cada usuario | usuarios x anuncios | Solo `usuario_id` |
| 16 | `auditoria_admin` | Bitácora append-only de acciones admin | acciones | `usuario_id` seudónimo |
| 17 | `uso_eventos` | Libro de consumo (créditos) | trabajos | `usuario_id` |
| 18 | `cuotas_uso` | Contadores diarios agregados | usuarios x días | `usuario_id` |
| 19 | `borrados` | Saga de derecho al olvido y lápidas | solicitudes | `usuario_id` |
| 20 | `ajustes` | Configuración global singleton | constante | No |
| 21 | `migraciones` | Registro de migraciones aplicadas | despliegues | No |
| 22 | `reportes` | Denuncias de contenido, avisos de derechos de autor (DMCA), casos de menores y abuso de voz | denuncias (pocas) | Mínimo (`usuario_id`; contacto del denunciante solo si pide respuesta, con borrado al cierre) |
| 23 | `documentos_legales` | Catálogo versionado e inmutable de los textos legales (términos, contrato, uso aceptable, privacidad, voz, cookies, casilla 18+) con su hash | versiones publicadas (pocas) | No |
| 24 | `aceptaciones` | Evidencia append-only de qué texto exacto (versión + hash) se mostró y aceptó cada sujeto (usuario o instalación anónima), cuándo y por qué acción | sujetos x documentos x cambios | `sujeto_id` (usuario o `install_id`; sin correo, sin IP) |
| 25 | `cambios_documentos` | Campaña de un cambio legal: tipo, fecha de entrada en vigor, avisos y conteos | cambios (pocos) | No |
| 26 | `correos_bloqueados` | HMAC del correo de un menor detectado o de un baneado por reincidencia, para impedir el re-registro (24 meses, TTL) | casos (pocos) | HMAC (identificador indirecto, no reversible sin pepper) |
| 27 | `huellas_bloqueadas` | SHA-256 de muestras de voz dadas de baja por denuncia que procede, para rechazar la misma muestra (24 meses, TTL) | casos (pocos) | Huella de un archivo (dato derivado de voz, sin audio) |

```mermaid
erDiagram
    USUARIOS ||--|| CREDENCIALES : "tiene"
    USUARIOS ||--o{ SESIONES : "abre"
    USUARIOS ||--o{ TOKENS_VERIFICACION : "solicita"
    USUARIOS ||--o{ PROYECTOS : "posee"
    USUARIOS ||--o{ VOCES_REFERENCIA : "sube (tipo propia)"
    USUARIOS ||--o{ ANUNCIOS_DESCARTES : "cierra"
    USUARIOS ||--o{ USO_EVENTOS : "consume"
    USUARIOS ||--o{ CUOTAS_USO : "acumula"
    USUARIOS ||--o{ TRABAJOS : "encola"
    USUARIOS ||--o| BORRADOS : "puede solicitar"
    ANUNCIOS ||--o{ ANUNCIOS_DESCARTES : "se descarta"
    PROYECTOS ||--|| GUIONES : "tiene"
    PROYECTOS ||--o{ ESCENAS : "contiene"
    PROYECTOS ||--o{ TRABAJOS : "genera"
    PROYECTOS ||--o{ EVENTOS_PROGRESO : "emite"
    PROYECTOS }o--o| VOCES_REFERENCIA : "usa"
    ESCENAS ||--o{ ESCENA_VERSIONES : "versiona"
    ESCENAS ||--o{ ASSETS : "produce"
    PROYECTOS ||--o{ ASSETS : "agrupa"
    VOCES_REFERENCIA ||--o{ ASSETS : "muestra y derivados"
    TRABAJOS ||--o{ EVENTOS_PROGRESO : "reporta"
    TRABAJOS }o--o| WORKERS : "lease de"
    TRABAJOS ||--o{ USO_EVENTOS : "factura"
    USUARIOS ||--o{ AUDITORIA_ADMIN : "es objetivo de"
    USUARIOS |o--o{ REPORTES : "presenta (opcional)"
    USUARIOS ||--o{ ACEPTACIONES : "acredita"
    DOCUMENTOS_LEGALES ||--o{ ACEPTACIONES : "texto aceptado"
    CAMBIOS_DOCUMENTOS ||--o{ DOCUMENTOS_LEGALES : "publica"
    CAMBIOS_DOCUMENTOS ||--o{ ACEPTACIONES : "avisos y reaceptaciones"
    VOCES_REFERENCIA }o--|| ACEPTACIONES : "atestación por muestra"
    REPORTES }o--o| PROYECTOS : "objetivo (opcional)"
    REPORTES }o--o| VOCES_REFERENCIA : "objetivo (opcional)"
    REPORTES }o--o| ASSETS : "objetivo video (opcional)"
    REPORTES ||--o{ AUDITORIA_ADMIN : "se audita"
    USUARIOS {
        ObjectId _id PK
        string correo_normalizado UK
        string usuario_normalizado UK
        string rol
        string estado
    }
    PROYECTOS {
        ObjectId _id PK
        ObjectId propietario_id FK
        string estado
        int rev
        bool borrado
    }
    ESCENAS {
        ObjectId _id PK
        ObjectId proyecto_id FK
        int orden
        object spec
        int version_actual
    }
    TRABAJOS {
        ObjectId _id PK
        string tipo
        string estado
        double puntaje
        object lease
        string clave_activa UK
    }
    ASSETS {
        ObjectId _id PK
        string tipo
        string ruta_relativa
        string sha256
    }
    REPORTES {
        ObjectId _id PK
        string tipo
        string estado
        string prioridad
        object objetivo
        date expira_en
    }
```

---

## 3. Colecciones

### 3.1 `usuarios`

Única colección con correo y nombre de usuario. **Nunca** contiene el hash (va en `credenciales`, para que ninguna proyección o serialización accidental lo filtre).

| Campo | Tipo | Notas |
|---|---|---|
| `_id` | ObjectId | |
| `correo` | string | Tal como lo escribió el usuario (para mostrar y enviar). <= 254. |
| `correo_normalizado` | string | Minúsculas, NFKC, dominio en punycode, sin recortar puntos ni `+tag` (no se asume el proveedor). **Único.** |
| `usuario` | string | Nombre público de la app, 3-24, `[A-Za-z0-9_.-]`. |
| `usuario_normalizado` | string | Plegado de mayúsculas (`casefold`) y sin confusables básicos. **Único.** Lista de reservados (`admin`, `root`, `soporte`, `ferimenty`...) validada en el dominio. |
| `rol` | string | `usuario` \| `admin`. No hay login de admin aparte: es el mismo login; el rol habilita la vista admin y exige reautenticación reciente para acciones sensibles (doc 06). |
| `estado` | string | `pendiente_verificacion` \| `activo` \| `suspendido` \| `suspendido_menor` \| `eliminando`. `suspendido_menor` (doc 13 §3.1): suspensión inmediata por indicio de menor; sin login (respuesta genérica, AUT-06), sin sesiones ni generación, voces bloqueadas y descargas cerradas, **datos aún existentes** para poder revertir un falso positivo; tope de 72 h, al vencer pasa a `eliminando` con `eliminacion.inmediata = true`. |
| `correo_verificado_en` | Date? | `null` hasta verificar. |
| `terminos` | object | `{acuerdo_version, aceptado_en, mayoria_declarada, aceptacion_id, cambio_pendiente?}`. **Es una copia de lectura rápida** de la última aceptación del paquete de documentos (la evidencia está en `aceptaciones`, §3.21; si difieren, manda `aceptaciones`). `acuerdo_version` = identificador del paquete vigente aceptado (p. ej. `2026-11-17.1`); `aceptado_en` = fecha y hora UTC de esa aceptación; `mayoria_declarada` = `true` si marcó la casilla "declaro que soy mayor de 18 años (o la mayoría de edad local si es mayor)"; `aceptacion_id` = `_id` de la fila `registro`/`reaceptacion` más reciente; `cambio_pendiente` = `{cambio_id, tipo, entra_en_vigor, reaceptacion_requerida}` mientras haya un cambio anunciado sin aceptar (lo lee el banner y la puerta de reaceptación, 04 §6.2). **Es un booleano: no se guarda fecha de nacimiento, edad ni IP.** El registro exige `mayoria_declarada = true` y la versión vigente exacta de cada documento (si no, 400/409 y no se crea nada, ni cuenta ni registro del rechazo). Al aceptar una versión nueva se actualiza la copia y se vuelve a pedir la declaración de mayoría de edad solo si el cambio la afecta. |
| `preferencias` | object | `{idioma: "es"\|"en", tema: "auto"\|"claro"\|"oscuro", formato_por_defecto: "9:16"\|"16:9"}`. |
| `limites` | object? | Override de cuotas por usuario (`{creditos_dia, videos_dia}`); `null` = política global (`ajustes`). |
| `cola_en_vuelo` | int | Trabajos activos o en cola del usuario (límite "1 activo + 2 en cola", doc 03 §7). Se incrementa con filtro `< 3` (§6.3). |
| `ultimo_acceso_dia` | Date? | Truncado al día (minimización). |
| `suspension` | object? | `{desde, motivo_codigo, caso_id?}` (código, no texto libre; p. ej. `menor_detectado`, `abuso_voz`, `derechos_autor_reincidente`; `caso_id` = `reportes._id`; el caso detallado vive en `reportes`). |
| `eliminacion` | object? | `{solicitada_en, ejecutar_en, inmediata: bool}`; solo si `estado = eliminando`. `inmediata = true` (menor detectado o baneo sin gracia): la saga de §9.2 corre sin los 7 días de gracia y sin enlace de cancelación. |
| `creado_en`, `actualizado_en`, `v` | Date, Date, int | |

```json
{
  "_id": {"$oid": "66f1a0000000000000000001"},
  "correo": "Ana.Perez@Example.com",
  "correo_normalizado": "ana.perez@example.com",
  "usuario": "AnaP",
  "usuario_normalizado": "anap",
  "rol": "usuario",
  "estado": "activo",
  "correo_verificado_en": {"$date": "2026-11-02T10:14:00Z"},
  "terminos": {"acuerdo_version": "2026-10.1", "aceptado_en": {"$date": "2026-11-02T10:10:00Z"}, "mayoria_declarada": true, "aceptacion_id": {"$oid": "66f1a1000000000000000001"}},
  "preferencias": {"idioma": "es", "tema": "auto", "formato_por_defecto": "9:16"},
  "limites": null,
  "cola_en_vuelo": 1,
  "ultimo_acceso_dia": {"$date": "2026-11-17T00:00:00Z"},
  "creado_en": {"$date": "2026-11-02T10:10:00Z"},
  "actualizado_en": {"$date": "2026-11-17T08:00:00Z"},
  "v": 1
}
```

Índices:

| Índice | Opciones | Para qué |
|---|---|---|
| `{correo_normalizado: 1}` | **único** | Registro, login, recuperación |
| `{usuario_normalizado: 1}` | **único** | Registro, login por usuario |
| `{estado: 1, creado_en: 1}` | | Limpieza de cuentas sin verificar |
| `{rol: 1}` | parcial `rol = "admin"` | Listar admins (pocos) |
| `{creado_en: -1, _id: -1}` | | Listado admin paginado por keyset |
| `{estado: 1, "eliminacion.ejecutar_en": 1}` | parcial `estado = "eliminando"` | Planificador de borrados |

Cuentas `pendiente_verificacion` sin verificar en 7 días se borran (§9). La búsqueda del admin es por prefijo anclado sobre `usuario_normalizado` o `correo_normalizado` (usa el índice único); nunca regex sin ancla.

### 3.2 `credenciales`

| Campo | Tipo | Notas |
|---|---|---|
| `_id` | ObjectId | |
| `usuario_id` | ObjectId | **Único** (una credencial de contraseña por usuario; la colección admite más tipos en el futuro, p. ej. passkeys, con índice `{usuario_id, tipo}`). |
| `tipo` | string | `contrasena` (todos los usuarios) \| `totp` (solo admin: factor extra invisible, secreto TOTP **cifrado a nivel de campo** con clave fuera de Mongo; no tiene `hash`) |
| `hash` | string | Cadena PHC de **Argon2id** (incluye sal y parámetros). Nunca se registra en logs. |
| `parametros_version` | int | Para re-hashear al iniciar sesión si suben los parámetros. |
| `fallos_consecutivos` | int | Se reinicia en login correcto. |
| `bloqueado_hasta` | Date? | Bloqueo temporal progresivo. |
| `cambiada_en` | Date | Al cambiarla se revocan todas las `sesiones` del usuario. |

```json
{"_id":{"$oid":"66f1a0000000000000000011"},"usuario_id":{"$oid":"66f1a0000000000000000001"},"tipo":"contrasena","hash":"$argon2id$v=19$m=19456,t=2,p=1$...$...","parametros_version":1,"fallos_consecutivos":0,"bloqueado_hasta":null,"cambiada_en":{"$date":"2026-11-02T10:10:00Z"}}
```

Índices: `{usuario_id: 1, tipo: 1}` único. El rol de aplicación de lectura de la API de listados no tiene acceso a esta colección (la API usa un único usuario Mongo, pero el repositorio de credenciales es el único código que la toca).

### 3.3 `sesiones` (refresh tokens)

Una sesión = una **familia** de refresh tokens con rotación y detección de reutilización. El token es opaco, de 256 bits aleatorios; se guarda su SHA-256 (no hace falta un hash lento: no es una contraseña de baja entropía).

| Campo | Tipo | Notas |
|---|---|---|
| `_id` | ObjectId | Es el `sid` que va en el access token. |
| `usuario_id` | ObjectId | |
| `token_actual_hash` | string | SHA-256 hex del refresh vigente. |
| `tokens_previos` | array | Últimos 3 `{hash, rotado_en}` para detectar reutilización. |
| `creada_en`, `ultimo_uso_en` | Date | |
| `expira_en` | Date | Caducidad absoluta: **14 días** para `usuario`, **8 h** para `admin` (decisión unificada con 06 AUT-03/ADM-09). **TTL.** |
| `inactiva_desde` | Date? | Para caducidad por inactividad, comprobada en la app: **24 h** para `usuario`, **60 min** para `admin` (ADM-09). |
| `revocada_en` | Date? | Logout, cambio de contraseña, reutilización detectada o acción admin. |
| `motivo_revocacion` | string? | `logout` \| `cambio_contrasena` \| `reutilizacion` \| `admin` \| `eliminacion` |
| `nivel` | string | `normal` \| `elevada` (admin reautenticado). |
| `elevada_hasta` | Date? | Ventana de reautenticación para acciones admin (15 min, ADM-09). |
| `cliente` | string | Clase gruesa: `"Chrome / macOS"`. Sin UA completo, sin IP. |

```json
{"_id":{"$oid":"66f1a0000000000000000101"},"usuario_id":{"$oid":"66f1a0000000000000000001"},"token_actual_hash":"9f2c...e1","tokens_previos":[{"hash":"77ab...03","rotado_en":{"$date":"2026-11-17T07:55:00Z"}}],"creada_en":{"$date":"2026-11-15T09:00:00Z"},"ultimo_uso_en":{"$date":"2026-11-17T08:00:00Z"},"expira_en":{"$date":"2026-11-29T09:00:00Z"},"revocada_en":null,"nivel":"normal","cliente":"Chrome / macOS"}
```

Rotación atómica: `findOneAndUpdate({_id, token_actual_hash: h, revocada_en: null, expira_en: {$gt: ahora}}, [pipeline que mueve token_actual a tokens_previos (conserva 3) y fija el nuevo hash])`. Si no coincide pero `h` está en `tokens_previos`, es **reutilización**: se revoca toda la sesión (`updateOne revocada_en`) y se registra evento de seguridad.

Índices: `{token_actual_hash: 1}` único; `{usuario_id: 1, revocada_en: 1, ultimo_uso_en: -1}` (listar/revocar sesiones del usuario); `{expira_en: 1}` **TTL** `expireAfterSeconds: 0`.

### 3.4 `tokens_verificacion`

Enlaces y **códigos de un solo uso** por correo. Un token largo (enlaces de verificación, recuperación) se guarda como SHA-256; un **código corto de acceso** (8 dígitos, A2F de cada login) tiene poca entropía y se guarda como **HMAC-SHA-256 con clave de servidor** (`otp_hmac_key`, en secretos, no en Mongo).

| Campo | Tipo | Notas |
|---|---|---|
| `_id` | ObjectId | |
| `usuario_id` | ObjectId | |
| `proposito` | string | `codigo_acceso` (A2F del login, para todos los usuarios) \| `verificar_correo` \| `recuperar_contrasena` \| `cambiar_correo` |
| `token_hash` | string | SHA-256 hex (enlaces). En `codigo_acceso` es el HMAC-SHA-256 del código. |
| `desafio_id` | string? | Solo `codigo_acceso`: identificador opaco de 128 bits devuelto en el paso 1 del login; único. Para cuentas inexistentes **no** se crea documento (el servidor responde igual y el paso 2 falla igual). |
| `intentos` | int? | Solo `codigo_acceso`: se incrementa de forma atómica en cada código erróneo; al 5.º fallo se borra el documento. |
| `cliente_hash` | string? | Solo `codigo_acceso`: ata el desafío al navegador que inició el login. |
| `correo_destino` | string? | Solo en `cambiar_correo` (correo nuevo pendiente de confirmar). |
| `envios` | int | Reenvíos (tope, p. ej. 5/día); `ultimo_envio_en` para el enfriamiento. |
| `creado_en`, `ultimo_envio_en` | Date | |
| `expira_en` | Date | **10 min** `codigo_acceso`, 24 h verificar/cambiar, 1 h recuperar. **TTL.** |

Se **consume con `findOneAndDelete`** (atómico, un solo uso) cuando el valor coincide; en `codigo_acceso` un valor erróneo hace `findOneAndUpdate $inc intentos` (máx. 5) y no consume. No hay `usado_en`. Un solo token vivo por `(usuario_id, proposito)`: se solicita con `upsert` (reemplaza hash y expiración; un reenvío de código invalida el anterior). El reenvío tiene espera de 60 s y máx. 5/hora (`envios`, `ultimo_envio_en`). El código y el HMAC nunca se registran en logs. La sesión (§3.3) solo se crea tras consumir el desafío.

Índices: `{token_hash: 1}` único; `{desafio_id: 1}` único parcial (`desafio_id` existe); `{usuario_id: 1, proposito: 1}` único; `{expira_en: 1}` TTL 0.

### 3.5 `proyectos`

Raíz de agregado del video. Reemplaza a `proyecto.json` (doc 01 §2.1, §6.4) **sin** `timeline` ni `guion` embebidos (van en `escenas` y `guiones`).

| Campo | Tipo | Notas |
|---|---|---|
| `_id`, `propietario_id` | ObjectId | |
| `nombre` | string | <= 120. |
| `idea` | string | `prompt_inicial`, <= 2000. Texto del usuario: puede contener datos personales sin querer; se trata como contenido (§10). |
| `duracion_objetivo_seg` | int | 20-180 (doc 03: máx. 3 min). |
| `aspecto` | string | `9:16` \| `16:9`. |
| `modo` | string | `rapido` \| `calidad` (perfil de LLM, doc 03 §2.2). |
| `estilo` | object | `{preset: "simple-eficaz"\|"hud-dark"\|"flat-night"\|"comic-warm", acento: "#RRGGBB"?, reparto: ["cuerpo","defensa",...], fondos_por_fase: {gancho:"blanco",...}}` (`style.json` del doc 02 §2.3). |
| `tonos_guion`, `restricciones_guion_catalogo` | array de string | Slugs de catálogo (doc 01 §2.5-2.6). |
| `restricciones_guion` | string | Texto libre <= 500. |
| `umbral_aprobacion_guion`, `max_iteraciones_guion` | double, int | Defaults 8.0 y 5 (se acota a <= 5). |
| `incluir_subtitulos`, `partes_video` | bool, int | Como el original. |
| `voz_id` | ObjectId? | Referencia a `voces_referencia` (`tipo` `propia` o `incluida`); `null` = voz incluida por defecto (`ajustes.voz_por_defecto_id`, doc 12 §3.3). |
| `estado` | string | Hito estable: `borrador` \| `guion_generado` \| `guion_aprobado` \| `produccion` \| `listo_ensamblar` \| `ensamblado` \| `archivado` (`editado` se expresa con la marca `editado: true`). Alineado con la máquina de estados del doc 04 §3.2: tras aprobar el guion, la **voz y las escenas son pistas independientes y paralelas** (el orden es irrelevante); solo el ensamblado final depende de ambas. |
| `pistas` | object | `{voz, escenas}`, cada una `pendiente` \| `en_curso` \| `lista` \| `obsoleta`. Con ambas en `lista` vigente el hito pasa a `listo_ensamblar`. |
| `trabajo_activo_id` | ObjectId? | Etapa en curso (lectura rápida para el front; la exclusión real la da el índice único de `trabajos`, §5.3). |
| `resumen` | object | `{n_escenas, duracion_real_seg, ultimo_render_asset_id}`. |
| `eventos_seq` | long | Contador monótono para `eventos_progreso`. |
| `borrado`, `borrado_en` | bool, Date? | Papelera 7 días. |
| `rev`, `v` | int | |
| `creado_en`, `actualizado_en` | Date | |

```json
{
  "_id": {"$oid": "66f1b0000000000000000001"},
  "propietario_id": {"$oid": "66f1a0000000000000000001"},
  "nombre": "Por qué estornudamos",
  "idea": "Explica por qué el cuerpo reacciona a la alergia, tono divertido.",
  "duracion_objetivo_seg": 60,
  "aspecto": "9:16",
  "modo": "rapido",
  "estilo": {"preset": "simple-eficaz", "acento": null, "reparto": ["cuerpo","defensa","sabio"], "fondos_por_fase": {"gancho":"blanco","concepto":"teal","mecanismo":"granate","peligro":"carbon","cierre":"marino"}},
  "tonos_guion": ["humor"], "restricciones_guion_catalogo": [], "restricciones_guion": "",
  "umbral_aprobacion_guion": 8.0, "max_iteraciones_guion": 3,
  "incluir_subtitulos": true, "partes_video": 1,
  "voz_id": null,
  "estado": "produccion",
  "pistas": {"voz": "lista", "escenas": "en_curso"},
  "trabajo_activo_id": null,
  "resumen": {"n_escenas": 16, "duracion_real_seg": 58.4, "ultimo_render_asset_id": null},
  "eventos_seq": 142,
  "borrado": false,
  "rev": 7, "v": 1,
  "creado_en": {"$date": "2026-11-17T08:00:00Z"}, "actualizado_en": {"$date": "2026-11-17T08:20:00Z"}
}
```

Índices:

| Índice | Para qué |
|---|---|
| `{propietario_id: 1, borrado: 1, actualizado_en: -1, _id: -1}` | **Listado del usuario** paginado por keyset (`actualizado_en`, `_id`) |
| `{propietario_id: 1, estado: 1, actualizado_en: -1}` | Filtro por estado en el listado |
| `{borrado: 1, borrado_en: 1}` parcial `borrado = true` | Vaciado de papelera |
| `{estado: 1, actualizado_en: -1}` | Panel admin (conteos por estado) |

### 3.6 `guiones`

Un documento por proyecto con sus versiones (acotadas). Equivale a `Guion`, `VersionGuion` y `FeedbackCritico` (doc 01 §2.1).

| Campo | Tipo | Notas |
|---|---|---|
| `proyecto_id` | ObjectId | **Único**. |
| `propietario_id` | ObjectId | |
| `versiones` | array (<= 20) | `{n, texto, feedback?: {score 0-10, comentarios, aprobado}, parrafos: [{id, texto, emocion, fase}], modelo: {id, perfil}, tokens: {entrada, salida}, creado_en}`; `parrafos` es el `script.json` del doc 02 §E1 (con marcas `*palabra*`). |
| `version_aprobada` | int? | |
| `aprobado_por_usuario`, `aprobado_en` | bool, Date? | |
| `rev` | int | |

```json
{"_id":{"$oid":"66f1b0000000000000000101"},"proyecto_id":{"$oid":"66f1b0000000000000000001"},"propietario_id":{"$oid":"66f1a0000000000000000001"},"versiones":[{"n":1,"texto":"Tu cuerpo tiene guardias...","feedback":{"score":8.4,"comentarios":"Buen gancho.","aprobado":true},"parrafos":[{"id":"p1","texto":"Tu cuerpo tiene guardias.","emocion":"humor","fase":"gancho"}],"modelo":{"id":"qwen3-4b-instruct","perfil":"rapido"},"tokens":{"entrada":612,"salida":890},"creado_en":{"$date":"2026-11-17T08:05:00Z"}}],"version_aprobada":1,"aprobado_por_usuario":true,"aprobado_en":{"$date":"2026-11-17T08:08:00Z"},"rev":3}
```

Índices: `{proyecto_id: 1}` único; `{propietario_id: 1}` (borrado). Nueva versión: `$push` con filtro `{"versiones.19": {$exists: false}}` para respetar el tope.

### 3.7 `escenas`

Cada escena es un beat (doc 02 §E2) con su spec de escena (doc 02 §6.2). Reemplaza a `NodoDeAccion`.

| Campo | Tipo | Notas |
|---|---|---|
| `_id`, `proyecto_id`, `propietario_id` | ObjectId | |
| `orden` | int | Pasos de 1000 para insertar entre dos escenas sin reindexar; se reindexa cuando se agota el hueco. |
| `etiqueta` | string | `s01`, `s02`... (`scene_id` de la spec; única por proyecto). |
| `beat` | object | `{t_start, t_end, para_ids[], concepto, tipo, emocion, fase}` (tiempos de `words.json`). |
| `narracion` | object | `{texto, palabras: [{t, ini, fin}]?}`; tiempos de palabra **absolutos** al audio global (corrige la ambigüedad "locales al nodo" del original). Si pesan mucho, `palabras` se guarda en un asset `words_json` y aquí solo la referencia. |
| `spec` | object | La spec JSON de escena completa (plantilla, `cast`, `props`, `bg`, `title`, `camera`, `transition_in`, `layers`...). Es **la fuente de verdad**: el HTML se recompila de ella. |
| `spec_hash` | string | SHA-256 de la spec canónica; clave de caché de captura (doc 02 §E6). |
| `estado` | string | `pendiente` \| `spec_lista` \| `compilada` \| `validada` \| `capturada` \| `degradada` (usó plantilla semilla tras agotar autocorrecciones) \| `error`. |
| `version_actual` | int | Apunta a `escena_versiones.version`. |
| `fragmento_svg` | string? | Hueco `<!-- LLM:SLOT -->` ya sanitizado (<= 20 KB). |
| `validacion` | object | `{ok, errores[], advertencias[], metricas{}}` (`report.json`, doc 02 §E5). |
| `assets` | object | `{png_id, art_png_id, text_png_id}` (cada uno `ObjectId` de `assets`). |
| `edicion_usuario` | bool | `true` si el usuario tocó la spec (el pipeline no la sobrescribe sin confirmación). |
| `rev`, `v`, `creado_en`, `actualizado_en` | | |

```json
{
  "_id": {"$oid": "66f1c0000000000000000007"},
  "proyecto_id": {"$oid": "66f1b0000000000000000001"},
  "propietario_id": {"$oid": "66f1a0000000000000000001"},
  "orden": 7000, "etiqueta": "s07",
  "beat": {"t_start": 14.7, "t_end": 18.6, "para_ids": ["p3"], "concepto": "primer contacto con el polen", "tipo": "duo", "emocion": "tension", "fase": "mecanismo"},
  "narracion": {"texto": "La primera vez que entra en contacto..."},
  "spec": {"scene_id": "s07", "beat_id": "b07", "t_start": 14.7, "duration": 3.9, "aspect": "9:16", "template": "duo-dialogue", "style_ref": "simple-eficaz", "phase": "mecanismo", "bg": {"token": "granate", "vignette": 1}, "title": {"text": "LA PRIMERA VEZ QUE ENTRA EN CONTACTO", "accent_word": null}, "chip": null, "cast": [{"id": "cuerpo", "pose": "front", "expression": "worried", "slot": "left", "scale": 1.0}, {"id": "defensa", "pose": "peek", "expression": "suspicious", "slot": "right", "scale": 0.6}], "props": [{"id": "flor", "slot": "above-left"}], "marks": ["sweat"], "hero": "cast.0", "framing": {"focus": {"x": 0.5, "y": 0.55}, "safe_profile": "tiktok-9x16"}, "camera": {"move": "push-in", "amount": 1, "anchor": "focus"}, "transition_in": {"kind": "cut"}, "layers": ["art", "text"], "caption_zone": "bottom", "sfx": []},
  "spec_hash": "b41c...9a",
  "estado": "capturada", "version_actual": 3,
  "validacion": {"ok": true, "errores": [], "advertencias": ["contraste_titulo_limite"], "metricas": {"contraste_min": 4.7}},
  "assets": {"png_id": {"$oid": "66f1d0000000000000000031"}, "art_png_id": null, "text_png_id": null},
  "edicion_usuario": false, "rev": 5, "v": 1,
  "creado_en": {"$date": "2026-11-17T08:10:00Z"}, "actualizado_en": {"$date": "2026-11-17T08:15:00Z"}
}
```

Índices: `{proyecto_id: 1, orden: 1}` (**timeline ordenado**); `{proyecto_id: 1, etiqueta: 1}` único; `{propietario_id: 1}` (borrado); `{proyecto_id: 1, estado: 1}` (progreso y "reintentar pendientes"). Ediciones parciales: `updateOne({_id, rev}, {$set: {"spec.title.text": ..., spec_hash, edicion_usuario: true}, $inc: {rev: 1}})`.

### 3.8 `escena_versiones`

Historial de lo que generó el LLM o editó el usuario (para deshacer, comparar y depurar). El **código HTML generado** vive aquí, no en `escenas`.

| Campo | Tipo | Notas |
|---|---|---|
| `escena_id`, `proyecto_id`, `propietario_id` | ObjectId | |
| `version` | int | Correlativa por escena; `(escena_id, version)` único. |
| `origen` | string | `llm` \| `usuario` \| `plantilla_semilla` \| `autocorreccion` |
| `intento` | int | 0-3 del bucle de autocorrección (doc 02 §6.5). |
| `spec` | object | Copia de la spec de esa versión. |
| `fragmento_svg` | string? | Antes y después del sanitizador (`{crudo_hash, limpio}`; el crudo no se guarda, solo su hash, para no acumular salida no confiable). |
| `html` | string | HTML estático compilado (< 150 líneas, ~20 KB; tope 200 KB en validador). |
| `html_hash` | string | SHA-256. Mismos bytes de entrada -> mismo hash (determinismo, doc 02 §3.9). |
| `compilador` | object | `{version, plantillas_version, chromium}` para reproducir. |
| `validacion` | object | Informe de esa versión. |
| `modelo` | object? | `{id, perfil, tokens_entrada, tokens_salida, ms}`. |
| `png_asset_id` | ObjectId? | Captura de esa versión si se conservó. |
| `creado_en` | Date | |

Retención: se conservan **las últimas 10 versiones por escena** más la vigente; el compilador poda al insertar (`deleteMany` de las más antiguas, borrando también su PNG si no es la vigente). Índices: `{escena_id: 1, version: -1}` único; `{proyecto_id: 1}`; `{propietario_id: 1}`.

### 3.9 `assets`

Referencias a archivos en disco (§4). Nunca contiene bytes.

| Campo | Tipo | Notas |
|---|---|---|
| `_id`, `propietario_id` | ObjectId | |
| `proyecto_id`, `escena_id`, `voz_id` | ObjectId? | Según el dueño lógico. |
| `tipo` | string | `png_escena` \| `png_arte` \| `png_texto` \| `voz_global` \| `audio_escena` \| `words_json` \| `subtitulos_ass` \| `clip_video` \| `video_final` \| `muestra_voz` \| `voz_derivado` \| `musica` |
| `origen` | object? | `{trabajo_id, clave}`: hace **idempotente** el resultado de un trabajo (si el worker repite, el índice único evita duplicar). |
| `almacen` | object | `{tipo: "disco", volumen: "datos", ruta_relativa: "u/66f1.../p/66f1.../png/s07.v3.png"}` (ver §4). |
| `mime`, `bytes`, `sha256` | string, long, string | |
| `ancho`, `alto`, `duracion_seg` | int, int, double | Según tipo. |
| `estado` | string | `subiendo` \| `listo` \| `huerfano` \| `retenido` \| `por_borrar`. `retenido` = video retenido por una denuncia de voz (doc 13 §8.4 nivel 2): no se ve ni se descarga, **no se borra**; el recolector lo ignora. |
| `expira_en` | Date? | Política de retención (video final 14-30 días, doc 03 §5/§7). **No es TTL de Mongo** (§9). Se **congela** mientras `estado = retenido` (se guarda el restante en `retencion_restante_seg`, tope del caso 60 días) y se recalcula al liberarse. |
| `retencion_restante_seg` | int? | Solo `retenido`: tiempo que le quedaba a `expira_en` al retenerse. |
| `creado_en` | Date | |

```json
{"_id":{"$oid":"66f1d0000000000000000031"},"propietario_id":{"$oid":"66f1a0000000000000000001"},"proyecto_id":{"$oid":"66f1b0000000000000000001"},"escena_id":{"$oid":"66f1c0000000000000000007"},"tipo":"png_escena","origen":{"trabajo_id":{"$oid":"66f1e0000000000000000055"},"clave":"png"},"almacen":{"tipo":"disco","volumen":"datos","ruta_relativa":"66f1a0000000000000000001/66f1b0000000000000000001/png/s07.v3.png"},"mime":"image/png","bytes":184220,"sha256":"3d0a...c4","ancho":1080,"alto":1920,"estado":"listo","expira_en":null,"creado_en":{"$date":"2026-11-17T08:15:00Z"}}
```

Índices: `{proyecto_id: 1, tipo: 1}`; `{escena_id: 1, tipo: 1}`; `{propietario_id: 1, tipo: 1}` (cuota de almacenamiento y borrado); `{"origen.trabajo_id": 1, "origen.clave": 1}` **único parcial** (`origen` existe); `{estado: 1, expira_en: 1}` parcial `expira_en` existe o `estado != "listo"` (recolector; excluye `retenido`).

### 3.10 `voces_referencia`

Catálogo único de voces (doc 12 §3.3 lo llama "catálogo `voces`"; el nombre físico se mantiene como `voces_referencia` para no romper referencias en 06/09/13). Cada documento tiene `tipo`: **`propia`** (muestra que el usuario sube para clonar; TTS con clonación, doc 03 §2.4: ~30 s de muestra) o **`incluida`** (las 2 voces gratis del producto, 1 masculina y 1 femenina, sintéticas y sin titular persona; doc 12). **Las voces `propia` son el dato más sensible del sistema** (la voz puede identificar a una persona): se tratan con consentimiento explícito, retención corta y borrado completo. Las `incluida` no son datos personales y no se borran con ninguna cuenta. Salvo que se diga lo contrario, los campos de abajo son de `propia`.

| Campo | Tipo | Notas |
|---|---|---|
| `_id` | ObjectId | |
| `tipo` | string | `incluida` \| `propia`. Inmutable. El recolector de caducidad, la saga de borrado de cuenta (§9.2) y el tope de 3 voces **filtran por `tipo = propia`**. |
| `propietario_id` | ObjectId? | Usuario dueño. `null` si `tipo = incluida`. |
| `etiqueta` | string | Nombre que el usuario le da ("mi voz"), <= 40. En `incluida`, el nombre de producto ("Voz Ferimenty 1"). |
| `estado` | string | `procesando` \| `lista` \| `rechazada` \| `bloqueada` \| `por_borrar`. `bloqueada` (término único en 04/05/06/07/09/13/legal) = **bloqueo automático e inmediato** al recibir una denuncia `voz_abuso` con objetivo identificable (doc 13 §8.4), o por decisión del admin: la muestra y los derivados quedan en cuarentena (sin uso ni lectura por workers), la voz no se puede usar para sintetizar (`423 VOICE_BLOCKED` en `POST /projects/{id}/voice` y al usarla), el usuario puede borrarla o presentar contranotificación; **solo una decisión humana** la restablece (`voz_restablecer`) o la borra (`voz_borrar`) (06 VOZ-10). Las voces `incluida` solo usan `lista`. |
| `muestra_asset_id` | ObjectId | Audio de referencia ya normalizado (mono, 24 kHz, recortado a <= 30 s). |
| `derivados` | array | `[{tipo: "embedding"\|"cache_tts", asset_id, modelo, version}]`. Se borran **siempre** junto con la muestra. |
| `duracion_seg`, `idioma` | double, string | |
| `consentimiento` | object | `{texto_version, aceptado_en, muestra_sha256, es_voz_propia_o_autorizada: true, finalidad: "sintesis_de_voz_del_propio_usuario", alcance: "solo_este_usuario"}`. Obligatorio: sin él no se inserta (validador). **Decisión unificada (README, 06 VOZ-01, política de voz): NO se guarda IP.** La prueba del consentimiento es: marca de tiempo (`aceptado_en`), versión del texto (`texto_version`, que incluye la declaración de mayoría de edad del titular) y SHA-256 del archivo de muestra subido (`muestra_sha256`, calculado antes de recodificar; el audio normalizado tiene su propio `assets.sha256`). La cuenta es `propietario_id`. **Nota para el abogado:** si exige más prueba (IP hasheada con sal rotatoria, o conservar el registro de consentimiento tras borrar la voz), es un cambio acotado (campo opcional `consentimiento.ip_hash` o colección de lápidas de consentimiento + migración + actualizar §10, la política de privacidad y 06 VOZ-01); mientras no lo exija, no se guarda. |
| `atestacion` | object | **Atestación obligatoria en CADA subida** (una por muestra, aunque el usuario ya haya subido otras): `{texto_version, texto_sha256, idioma, aceptado_en, declaraciones: [codigos], aceptacion_id}`. `texto_sha256` = hash del texto exacto mostrado (de `documentos_legales`, código `atestacion_voz`); `declaraciones` = códigos marcados en una sola casilla con el texto completo visible: `titular_o_autorizado`, `titular_mayor_de_edad`, `no_figura_publica_ni_tercero_sin_permiso`, `solo_mis_videos`, `no_suplantar`; `aceptacion_id` = fila de `aceptaciones` con `accion = voz_subida` (misma transacción). Sin ella no se inserta (validador). El texto en es/en está en `docs/legal/politica-de-voz-clonada-y-consentimiento.md` §3. Sin IP. |
| `titular` | object | `{tipo: "propia" \| "tercero_autorizado"}`; no se pide el nombre del tercero (minimización: la prueba de autorización la conserva el usuario y se le puede exigir ante una denuncia). |
| `bloqueo` | object? | Solo si `estado = bloqueada`: `{caso_id, desde, motivo_codigo}` (`caso_id` = `reportes._id`; códigos de `reportes`, §3.19). |
| `uso` | object | `{ultimo_uso_en, veces}` |
| `retencion` | object | `{expira_en, aviso_enviado_en}`: por defecto 180 días tras el último uso, con aviso por correo a los 150. **Solo `propia`**; en `incluida` es `null` y no hay recolector de caducidad (equivale a `caduca_en = null` de doc 12). |
| `genero`, `idioma_voz` | string | `masculina` \| `femenina` \| `neutra` (opcional en `propia`, **obligatorio** en `incluida`) e idioma (`es`, `en`; obligatorio en `incluida`; en `propia` es `idioma`, detectado). |
| `modelo_tts`, `modelo_version` | string | Modelo con el que se calculó el embedding; en `incluida` indica compatibilidad (si cambia el modelo, se regeneran desde el WAV de referencia). |
| `asset_embedding_id`, `asset_muestra_ui_id` | ObjectId? | Solo `incluida`: embedding precalculado y muestra de 10 s para la UI (activos del sistema, no se borran con ninguna cuenta). En `propia` el embedding vive en `derivados`. |
| `licencia`, `fuente`, `atribucion_texto`, `requiere_atribucion` | string, string, string, bool | Solo `incluida`, obligatorios (atribuciones de doc 12 §4; alimentan la página "Créditos y licencias"). |
| `activa` | bool | Solo `incluida`: permite retirar una voz sin borrar el histórico. |
| `creado_en` | Date | |

```json
{"_id":{"$oid":"66f1f0000000000000000001"},"tipo":"propia","propietario_id":{"$oid":"66f1a0000000000000000001"},"etiqueta":"mi voz","estado":"lista","muestra_asset_id":{"$oid":"66f1d0000000000000000099"},"derivados":[{"tipo":"embedding","asset_id":{"$oid":"66f1d0000000000000000100"},"modelo":"pocket-tts","version":"1"}],"duracion_seg":28.4,"idioma":"es","consentimiento":{"texto_version":"voz-2026-10","aceptado_en":{"$date":"2026-11-03T19:00:00Z"},"muestra_sha256":"3b1f...c4","es_voz_propia_o_autorizada":true,"finalidad":"sintesis_de_voz_del_propio_usuario","alcance":"solo_este_usuario"},"uso":{"ultimo_uso_en":{"$date":"2026-11-17T08:05:00Z"},"veces":4},"retencion":{"expira_en":{"$date":"2027-05-16T08:05:00Z"},"aviso_enviado_en":null},"creado_en":{"$date":"2026-11-03T19:00:00Z"}}
```

Reglas (el detalle de seguridad va en el doc 06):
- **Voces `incluida`** (doc 12 §3.3): `propietario_id = null`, `consentimiento = null`, `atestacion = null`, sin caducidad; las crea y retira solo el admin (migración o acción auditada); lectura para cualquier usuario autenticado (excepción explícita a AZ-01, que exige `propietario_id` en el resto de recursos); el admin sí las gestiona (no son datos de nadie). El validador exige `consentimiento` y `atestacion` solo si `tipo = propia` y `genero`, `idioma_voz`, `licencia`, `fuente`, `atribucion_texto` solo si `tipo = incluida`. `proyectos.voz_id = null` significa "voz incluida por defecto" (`ajustes.voz_por_defecto_id`). En el puerto de síntesis, `VozRef` es un enum `Incluida(id) | Propia(id)` (04 §5.1).
- Tope de 3 voces **propias** por usuario (las `incluida` no cuentan; se comprueba con filtro atómico en la inserción; el rechazo no consume la atestación). Cada subida exige la atestación y es independiente de las anteriores. Una voz solo la usa su propietario; nunca se comparte ni se usa para entrenar/afinar modelos.
- El usuario puede **revocar el consentimiento = borrar la voz** desde su cuenta; el borrado es inmediato en BD y encola `limpiar_assets` (muestra y derivados). Los videos ya generados con esa voz **no se borran** salvo que el usuario lo pida (se le pregunta); al borrar la cuenta sí se borran todos.
- El admin **no puede escuchar ni descargar** la muestra de una voz `propia`; solo puede ver metadatos y **bloquear/restablecer/borrar** (acción auditada) ante abuso (suplantación).
- **Borrado criptográfico**: cada archivo de muestra y derivado de una voz `propia` se guarda cifrado con su **clave de archivo propia** (envuelta con la clave maestra, doc 10 §2.9); borrar la voz o cerrar un caso "procede" destruye esa clave, lo que deja ilegibles también las copias en backups. Al cerrar "procede", la huella SHA-256 de la muestra pasa a `huellas_bloqueadas` (§3.23) y no se conserva el embedding (doc 13 §8.7).
- La muestra se guarda fuera de la carpeta de proyectos (`voces/`), con permisos 0600 y copia en backup cifrado (§11).

Índices: `{propietario_id: 1, creado_en: -1}`; `{tipo: 1, activa: 1}` parcial `tipo = "incluida"` (catálogo de la pantalla de voz); `{estado: 1, "retencion.expira_en": 1}` parcial `tipo = "propia"` (recolector de caducadas); `{muestra_asset_id: 1}`; `{"consentimiento.muestra_sha256": 1}` (detectar la misma muestra subida por dos cuentas distintas: señal de abuso, sin comparar audio); `{"atestacion.aceptacion_id": 1}`.

### 3.11 `trabajos` (cola)

Cola de MongoDB con **leases** (doc 03 §8.2: claim, heartbeat, complete). Detalle de operaciones en §5.

| Campo | Tipo | Notas |
|---|---|---|
| `_id` | ObjectId | |
| `tipo` | string | `guion_generar` \| `guion_criticar` \| `voz_sintetizar` \| `voz_alinear` \| `beats_planificar` \| `escena_generar` \| `escena_capturar` \| `ensamblar` \| `enviar_correo` \| `limpiar_assets` |
| `capacidad` | string | Requisito del worker: `llm-4b` \| `llm-8b-commercial` \| `tts` \| `render` \| `cpu` (doc 03 §8.2). |
| `usuario_id`, `proyecto_id`, `escena_id?` | ObjectId | |
| `estado` | string | `en_cola` \| `reclamado` \| `corriendo` \| `completado` \| `fallido` \| `cancelado` \| `muerto` (agotó reintentos; "dead letter" visible al admin). |
| `prioridad` | int | 0-4 según la **tabla única** de doc 03 §7.1 / doc 04 §4.4: P0 guion rápido (inmediato), **P1 regeneración manual de una escena y etapas cortas** (alguien espera), P2 escenas en modo rápido (normal), P3 thinking/calidad, P4 "regenerar todo", lotes y cuota superada (segundo plano); la cuota blanda la degrada uno o dos niveles. |
| `puntaje` | double | Orden de despacho (**menor primero**), calculado por el planificador al encolar (cola justa ponderada por usuario) y rebajado por el envejecimiento (*aging*). El algoritmo concreto va en el doc 04. |
| `coste_estimado` | object | `{tokens, segundos_audio}` para la estimación de espera honesta. |
| `entrada` | object | Parámetros pequeños y referencias (ids, hashes). **Sin texto del usuario ni correos** si se puede evitar; el trabajo lee el contenido por id. |
| `clave_activa` | string? | Exclusión mutua (ver abajo). Se **elimina** (`$unset`) al llegar a estado terminal. |
| `clave_idempotencia` | string? | Para que reintentos del cliente no dupliquen. |
| `intentos`, `max_intentos` | int | |
| `visible_desde` | Date | Para backoff: no se reclama antes de esta hora. |
| `lease` | object? | `{worker_id, token, epoca, reclamado_en, heartbeat_en, expira_en}`. |
| `cancelar_solicitado` | bool | El worker lo ve en el latido y aborta. |
| `progreso` | object | `{paso_actual, paso_total, etapa}` (último; el histórico va a `eventos_progreso`). |
| `resultado` | object? | `{asset_ids[], metricas}`; **sin** contenidos grandes. |
| `error` | object? | `{codigo, mensaje_corto, reintentable}`; el mensaje no incluye datos del usuario. |
| `encolado_en`, `iniciado_en`, `terminado_en` | Date | |
| `expira_en` | Date? | Se fija al terminar (+30 días): **TTL** seguro (el trabajo ya no tiene efectos). |

`clave_activa` implementa "una etapa por proyecto" (doc 01 §8.6): por ejemplo `p:66f1b...:etapa` para etapas de proyecto, o `e:66f1c...:regen` para regeneraciones de una escena. Un índice **único parcial** impide dos trabajos activos con la misma clave.

```json
{
  "_id": {"$oid": "66f1e0000000000000000055"},
  "tipo": "escena_generar", "capacidad": "llm-4b",
  "usuario_id": {"$oid": "66f1a0000000000000000001"}, "proyecto_id": {"$oid": "66f1b0000000000000000001"}, "escena_id": {"$oid": "66f1c0000000000000000007"},
  "estado": "corriendo", "prioridad": 2, "puntaje": 1731830400.5,
  "coste_estimado": {"tokens": 900, "segundos_audio": 0},
  "entrada": {"version_base": 2, "modo": "rapido"},
  "clave_activa": "e:66f1c0000000000000000007:gen",
  "clave_idempotencia": "cli-7c1e-escena-7-v3",
  "intentos": 1, "max_intentos": 3,
  "visible_desde": {"$date": "2026-11-17T08:12:00Z"},
  "lease": {"worker_id": {"$oid": "66f100000000000000000002"}, "token": "k3Zp...", "epoca": 1, "reclamado_en": {"$date": "2026-11-17T08:12:05Z"}, "heartbeat_en": {"$date": "2026-11-17T08:12:35Z"}, "expira_en": {"$date": "2026-11-17T08:13:35Z"}},
  "cancelar_solicitado": false,
  "progreso": {"paso_actual": 2, "paso_total": 4, "etapa": "autocorreccion"},
  "encolado_en": {"$date": "2026-11-17T08:12:00Z"}, "iniciado_en": {"$date": "2026-11-17T08:12:05Z"}
}
```

Índices:

| Índice | Opciones | Para qué |
|---|---|---|
| `{estado: 1, capacidad: 1, puntaje: 1, _id: 1}` | | **Reclamo** (claim): filtra por estado y capacidades del worker y ordena por puntaje |
| `{estado: 1, "lease.expira_en": 1}` | parcial `estado in [reclamado, corriendo]` | **Reaper** de leases vencidos |
| `{clave_activa: 1}` | **único parcial** `clave_activa: {$exists: true}` | Una etapa activa por proyecto/escena |
| `{usuario_id: 1, clave_idempotencia: 1}` | **único parcial** `clave_idempotencia` existe | Idempotencia del encolado |
| `{usuario_id: 1, estado: 1, encolado_en: -1}` | | "Mis trabajos" y cálculo de cuota blanda |
| `{proyecto_id: 1, encolado_en: -1}` | | Trabajos del proyecto en pantalla |
| `{estado: 1, visible_desde: 1}` | parcial `estado = "en_cola"` | Backoff y estimación de espera |
| `{expira_en: 1}` | **TTL** 0 | Limpieza de terminados |

### 3.12 `eventos_progreso`

Alimenta el SSE (`GET /proyectos/{id}/eventos`, doc 01 §6). **Efímero**.

| Campo | Tipo | Notas |
|---|---|---|
| `proyecto_id`, `propietario_id` | ObjectId | |
| `trabajo_id` | ObjectId | |
| `seq` | long | Del contador `proyectos.eventos_seq` (`$inc` atómico); sirve como `Last-Event-ID` para reanudar el SSE sin perder eventos. |
| `tipo` | string | `inicio` \| `paso` \| `aviso` \| `fin` \| `error` \| `cancelado` |
| `etapa` | string | |
| `mensaje_clave` | string | Clave de i18n (`progreso.escena.compilando`), no texto libre. |
| `params` | object | Números y ids (`{n: 7, total: 16}`). |
| `hora` | Date | |
| `expira_en` | Date | `hora` + 48 h. **TTL.** |

```json
{"proyecto_id":{"$oid":"66f1b0000000000000000001"},"propietario_id":{"$oid":"66f1a0000000000000000001"},"trabajo_id":{"$oid":"66f1e0000000000000000055"},"seq":142,"tipo":"paso","etapa":"escena_generar","mensaje_clave":"progreso.escena.compilando","params":{"n":7,"total":16},"hora":{"$date":"2026-11-17T08:12:40Z"},"expira_en":{"$date":"2026-11-19T08:12:40Z"}}
```

Índices: `{proyecto_id: 1, seq: 1}` único (lectura incremental `seq > last`); `{expira_en: 1}` TTL 0. Se limita la tasa de emisión (<= 2 eventos/s por trabajo) para acotar escrituras. El back puede empujar por **change stream** sobre esta colección o por canal en memoria; el polling por `seq` es el respaldo.

### 3.13 `workers`

| Campo | Tipo | Notas |
|---|---|---|
| `_id` | ObjectId | |
| `nombre` | string | `worker-llm-1`, `worker-media-1`. |
| `identidad_cert` | string | Identidad URI del certificado mTLS del worker (`urn:ferimenty:svc:worker-llm-1`), emitido por la CA interna (doc 04 §1.2); el backend rechaza el `claim` si no coincide con un worker activo. |
| `capacidades` | array | Declaradas y **autorizadas por el admin** (`llm-twil-nc` solo para el dueño, doc 03 §8.2). |
| `token_hash` | string | SHA-256 del token de worker (rotable). Se exige **además** del certificado mTLS (doc 06 IPC-02, TLS-04); no es una alternativa. |
| `activo`, `revocado_en` | bool, Date? | |
| `ultimo_latido_en`, `version` | Date, string | |
| `creado_en` | Date | |

Índices: `{token_hash: 1}` único; `{activo: 1, ultimo_latido_en: -1}`.

### 3.14 `anuncios` y `anuncios_descartes`

`anuncios` (avisos globales creados por el admin):

| Campo | Tipo | Notas |
|---|---|---|
| `contenido` | object | `{es: {titulo, cuerpo}, en: {titulo, cuerpo}}`; `cuerpo` en Markdown restringido (se sanea al mostrar). |
| `severidad` | string | `info` \| `aviso` \| `critico` \| `mantenimiento` |
| `audiencia` | string | `todos` \| `usuarios` \| `admins` |
| `desde`, `hasta` | Date | Ventana de visibilidad. |
| `descartable` | bool | |
| `publicado` | bool | Borrador vs publicado. |
| `creado_por` | ObjectId | Admin. |
| `creado_en`, `actualizado_en` | Date | |
| `expira_en` | Date | `hasta` + 30 días. **TTL.** |

```json
{"_id":{"$oid":"66f200000000000000000001"},"contenido":{"es":{"titulo":"Mantenimiento el sábado","cuerpo":"La cola se pausa de 02:00 a 03:00 UTC."},"en":{"titulo":"Maintenance on Saturday","cuerpo":"The queue pauses 02:00-03:00 UTC."}},"severidad":"mantenimiento","audiencia":"todos","desde":{"$date":"2026-11-20T00:00:00Z"},"hasta":{"$date":"2026-11-21T04:00:00Z"},"descartable":true,"publicado":true,"creado_por":{"$oid":"66f1a0000000000000000009"},"creado_en":{"$date":"2026-11-17T09:00:00Z"},"actualizado_en":{"$date":"2026-11-17T09:00:00Z"},"expira_en":{"$date":"2026-12-21T04:00:00Z"}}
```

Índices `anuncios`: `{publicado: 1, audiencia: 1, desde: 1, hasta: 1}` (vigentes ahora); `{expira_en: 1}` TTL 0.

`anuncios_descartes`: `{usuario_id, anuncio_id, en, expira_en}`. Índices: `{usuario_id: 1, anuncio_id: 1}` único; `{expira_en: 1}` TTL 0 (= `expira_en` del anuncio).

### 3.15 `auditoria_admin`

Bitácora **append-only** de toda acción de un admin que afecte a otros usuarios o al sistema, y de accesos a contenido ajeno.

| Campo | Tipo | Notas |
|---|---|---|
| `_id` | ObjectId | |
| `hora` | Date | |
| `actor_id` | ObjectId | Admin (no se copia su correo). |
| `accion` | string | `usuario_suspender` \| `usuario_reactivar` \| `usuario_eliminar` \| `usuario_cambiar_rol` \| `sesion_revocar` \| `proyecto_ver` \| `proyecto_borrar` \| `voz_borrar` \| `voz_bloquear` \| `voz_restablecer` \| `video_retener` \| `video_liberar` \| `contranotificacion_registrar` \| `strike_aplicar` \| `menor_suspender` \| `menor_verificar` \| `menor_borrar` \| `menor_revertir` \| `bloqueo_correo_alta` \| `bloqueo_correo_baja` \| `reporte_ver` \| `reporte_resolver` \| `reporte_descartar` \| `anuncio_crear` \| `anuncio_editar` \| `legal_publicar` \| `legal_retirar` \| `legal_cambio_programar` \| `legal_cambio_cancelar` \| `trabajo_cancelar` \| `trabajo_reencolar` \| `worker_alta` \| `worker_revocar` \| `ajuste_cambiar` \| `limite_usuario_cambiar` |
| `objetivo` | object | `{tipo, id}` (ObjectId; tras el borrado de cuenta queda un id sin identidad asociada). |
| `motivo` | string | Obligatorio, <= 300; instrucción al admin de **no escribir datos personales**. |
| `cambios` | object? | Diff de campos **no personales** (`{"limites.creditos_dia": [100, 200]}`). |
| `resultado` | string | `ok` \| `denegado` \| `error` |
| `solicitud_id` | string | Correlación con los logs de la app. |
| `hash_prev`, `hash` | string | Cadena: `hash = SHA-256(hash_prev + JSON canónico del documento)`; hace evidente un borrado/edición. |
| `expira_en` | Date | `hora` + 12 meses. **TTL.** |

```json
{"_id":{"$oid":"66f300000000000000000001"},"hora":{"$date":"2026-11-17T09:30:00Z"},"actor_id":{"$oid":"66f1a0000000000000000009"},"accion":"usuario_suspender","objetivo":{"tipo":"usuario","id":{"$oid":"66f1a0000000000000000042"}},"motivo":"Reporte de abuso #118","cambios":{"estado":["activo","suspendido"]},"resultado":"ok","solicitud_id":"req-8f3a","hash_prev":"ab12...","hash":"c9d0...","expira_en":{"$date":"2027-11-17T09:30:00Z"}}
```

Índices: `{hora: -1}`; `{actor_id: 1, hora: -1}`; `{"objetivo.tipo": 1, "objetivo.id": 1, hora: -1}`; `{accion: 1, hora: -1}`; `{expira_en: 1}` TTL 0.
**Permisos**: el servicio usa un usuario de Mongo distinto para esta colección con solo `find` e `insert` (sin `update`/`remove`); el TTL lo ejecuta el servidor y no requiere ese permiso. La cadena de hashes se verifica en un trabajo semanal.

### 3.16 `uso_eventos` y `cuotas_uso`

Soportan las cuotas blandas con cola justa y los **créditos de cómputo** (doc 03 §7): tokens generados + segundos de audio.

`uso_eventos` (libro, para la ventana móvil de 24 h y auditoría de consumo):

| Campo | Tipo | Notas |
|---|---|---|
| `usuario_id`, `trabajo_id`, `proyecto_id` | ObjectId | |
| `tipo` | string | `tokens_llm` \| `segundos_audio` \| `segundos_video` \| `escena` |
| `cantidad`, `creditos` | double | `creditos` según tabla de ponderación en `ajustes`. |
| `hora` | Date | |
| `expira_en` | Date | `hora` + 35 días. **TTL.** |

Se escribe **una vez al completar** el trabajo (no por token). Índices: `{usuario_id: 1, hora: -1}` (suma de la ventana de 24 h); `{trabajo_id: 1, tipo: 1}` único (idempotencia); `{expira_en: 1}` TTL 0.

`cuotas_uso` (contador diario, agregado y sin referencias a contenido):

```json
{"_id":{"$oid":"66f400000000000000000001"},"usuario_id":{"$oid":"66f1a0000000000000000001"},"dia":"2026-11-17","creditos":42.5,"videos":2,"segundos_video":118,"tokens_llm":31200,"escenas":29,"almacenamiento_bytes":null,"expira_en":{"$date":"2027-12-17T00:00:00Z"}}
```

Índices: `{usuario_id: 1, dia: -1}` único; `{dia: 1}` (panel admin de uso global); `{expira_en: 1}` TTL 0 (13 meses). Actualización: `updateOne({usuario_id, dia}, {$inc: {...}}, upsert)`, atómica. El almacenamiento ocupado por usuario se obtiene sumando `assets.bytes` (índice `{propietario_id, tipo}`) y se cachea en `usuarios` solo si hace falta.

### 3.17 `borrados` (derecho al olvido)

Saga reanudable y **lápida** para reaplicar borrados tras restaurar un backup (§9.3). No contiene correo ni usuario.

```json
{"_id":{"$oid":"66f500000000000000000001"},"usuario_id":{"$oid":"66f1a0000000000000000001"},"motivo":"usuario","estado":"en_curso","solicitado_en":{"$date":"2026-11-17T10:00:00Z"},"ejecutar_en":{"$date":"2026-11-24T10:00:00Z"},"iniciado_en":null,"pasos":{"trabajos":false,"assets_archivos":false,"voces":false,"escenas":false,"guiones":false,"proyectos":false,"eventos":false,"sesiones_tokens":false,"uso":false,"descartes":false,"reportes":false,"credenciales":false,"usuario":false},"completado_en":null,"expira_en":null}
```

`estado`: `programado` \| `en_curso` \| `completado` \| `cancelado`. `motivo`: `usuario` (por defecto) \| `admin` \| `menor_detectado` \| `cierre_por_reincidencia`; con `menor_detectado` o baneo sin gracia, `ejecutar_en = ahora` y la lápida se conserva igual. Al completar se fija `expira_en = completado_en + 60 días` (> retención de backups). Índices: `{usuario_id: 1}` único; `{estado: 1, ejecutar_en: 1}`; `{expira_en: 1}` TTL 0.

### 3.18 `ajustes` y `migraciones`

`ajustes` (singletons con `_id` cadena): `cuotas` (límites globales, ponderación de créditos, tope de cola por usuario), `colas` (duraciones de lease por tipo, `max_intentos`, backoff), `retencion` (días por tipo de asset/evento), `lider_planificador` (lease del planificador único, `{instancia, expira_en}`), `modo_mantenimiento`. Los cambios los hace el admin y se auditan (`ajuste_cambiar`).

`migraciones`: `{_id: "0003_indices_trabajos", aplicada_en, checksum, duracion_ms, version_app}` y el documento `_id: "bloqueo"` con lease (§12).

### 3.19 `reportes` (denuncias, avisos de derechos de autor, menores y abuso de voz)

Soporta el canal `/reportar` y el procedimiento de la Política de Contenido y Moderación (`docs/legal/politica-de-contenido-y-moderacion.md` §4-§7), 06 PER-05 y 09 §6.2/§12.9. **Nunca guarda el contenido denunciado** (ni texto, ni audio, ni copia del archivo): solo ids, códigos, hashes y fechas; el admin llega al contenido solo con `proyecto_ver` auditado.

| Campo | Tipo | Notas |
|---|---|---|
| `_id` | ObjectId | Número de caso visible para el denunciante (`_id` en hex corto). |
| `tipo` | string | `contenido` (violencia, odio, acoso, suplantación, etc.) \| `derechos_autor` (aviso DMCA / DSA art. 16 o contra-aviso) \| `menor` \| `voz_abuso` (voz sin autorización, suplantación o deepfake). |
| `motivo_codigo` | string | Código enumerado, no texto libre. Para `menor`: `usuario_menor_detectado` \| `aviso_tutor` \| `contenido_sexual_menores` \| `declaracion_propia` \| `hallazgo_admin` \| `aviso_soporte`. Para `voz_abuso`: `voz_sin_autorizacion` \| `suplantacion` \| `titular_revoca`. |
| `prioridad` | string | `critica` (`menor`: respuesta y medida inmediatas) \| `alta` (`voz_abuso`: 24-72 h) \| `normal` (derechos de autor 5 días hábiles; resto 7 días). Los plazos de la política son objetivos `[POR COMPLETAR]`. |
| `origen` | string | `usuario` (autenticado) \| `externo` (formulario sin cuenta) \| `filtro` (bloqueo automático de entrada/salida) \| `admin`. |
| `reportante_usuario_id` | ObjectId? | Solo si estaba autenticado. Se pone a `null` al borrar su cuenta (anonimiza; no borra el caso). |
| `contacto` | object? | `{correo, relacion}` (`relacion`: `titular_voz` \| `representante` \| `titular_derechos` \| `tercero` \| `tutor`). **Solo si el denunciante pide respuesta** (o, en `derechos_autor`, si el aviso lo exige). Único lugar de la colección con un correo; cifrado a nivel de campo no es necesario (vive poco), pero se excluye de logs y de proyecciones del listado. |
| `descripcion` | string? | <= 1000 caracteres, escrita por el denunciante; se trata como dato personal potencial (se borra junto con `contacto`). |
| `objetivo` | object | `{tipo: "proyecto"\|"video"\|"voz"\|"usuario"\|"otro", id: ObjectId?, propietario_id: ObjectId?, sha256: string?}`. `propietario_id` se desnormaliza al crear (reincidencia y estado de cuenta). `sha256` identifica el archivo sin conservarlo. |
| `estado` | string | `abierto` \| `en_revision` \| `resuelto` \| `descartado` \| `en_apelacion` (revisión de decisiones, política §7: la hace otro miembro del equipo). |
| `medida` | object? | `{codigo, aplicada_en, auditoria_id}`; `codigo`: `ninguna` \| `rechazo_trabajo` \| `video_retirado` \| `proyecto_retirado` \| `voz_bloqueada` \| `voz_borrada` \| `videos_retenidos` \| `cuenta_suspendida` \| `cuenta_suspendida_menor` \| `cuenta_cerrada` \| `notificado_autoridad`. |
| `contranotificacion` | object? | Solo `voz_abuso` (y `derechos_autor` como contra-aviso): `{recibida_en, texto, texto_expira_en, decision}`; `texto` <= 1500 caracteres, dato personal (se vacía en `texto_expira_en` = cierre del caso + 90 días); `decision`: `procede` \| `no_procede` \| `pendiente`. Se registra con `POST /voices/{id}/counter-notice` (04 §6.2) y no se comparte con el denunciante salvo obligación legal [J]. |
| `acuse_enviado_en` | Date? | Cuándo se envió el acuse automático al denunciante (plantilla B1 de doc 13). |
| `retencion_legal` | object? | `{motivo, hasta}`: casos con conservación impuesta por ley (p. ej. `menor` con contenido sexual); prevalece sobre `expira_en` y se fija con el abogado. |
| `apelacion` | object? | `{solicitada_en, resuelta_en?, resuelta_por?, resultado?}`; la resuelve un admin distinto del que decidió (`estado = en_apelacion`). |
| `strike` | bool | `true` si el caso se resolvió a favor del denunciante y cuenta como strike del `objetivo.propietario_id` (caduca a los 12 meses del cierre; doc 13 §8.9). Por defecto `false`. |
| `dmca` | object? | Solo `derechos_autor`: `{elementos_completos: bool, contra_aviso_en: Date?, restablecer_desde: Date?}`. El texto íntegro del aviso (identificación de la obra, firma, declaraciones) llega por correo al agente designado y no se copia aquí. `elementos_completos = false` -> no se tramita (política §5.1). |
| `resuelto_por` | ObjectId? | Admin (no se copia su correo). |
| `creado_en`, `atendido_en`, `cerrado_en` | Date, Date?, Date? | `atendido_en` = primera respuesta (mide los plazos objetivo). |
| `contacto_expira_en` | Date? | Cuándo se vacían `contacto` y `descripcion` (ver retención). |
| `expira_en` | Date | `cerrado_en` + 12 meses `[POR COMPLETAR: confirmar con abogado]`; mientras está abierto, `creado_en` + 36 meses (tope de seguridad). **TTL**: el documento no tiene archivos asociados. |
| `v` | int | |

```json
{"_id":{"$oid":"66f600000000000000000001"},"tipo":"voz_abuso","motivo_codigo":"voz_sin_autorizacion","prioridad":"alta","origen":"externo","reportante_usuario_id":null,"contacto":{"correo":"titular@example.org","relacion":"titular_voz"},"descripcion":"Es mi voz, no autorice nada.","objetivo":{"tipo":"voz","id":{"$oid":"66f1f0000000000000000001"},"propietario_id":{"$oid":"66f1a0000000000000000042"}},"estado":"en_revision","medida":{"codigo":"voz_bloqueada","aplicada_en":{"$date":"2026-11-17T09:40:00Z"},"auditoria_id":{"$oid":"66f300000000000000000007"}},"contranotificacion":null,"acuse_enviado_en":{"$date":"2026-11-17T09:12:05Z"},"retencion_legal":null,"apelacion":null,"strike":false,"dmca":null,"resuelto_por":null,"creado_en":{"$date":"2026-11-17T09:12:00Z"},"atendido_en":{"$date":"2026-11-17T09:40:00Z"},"cerrado_en":null,"contacto_expira_en":null,"expira_en":{"$date":"2029-11-17T09:12:00Z"},"v":1}
```

Índices:

| Índice | Opciones | Para qué |
|---|---|---|
| `{estado: 1, prioridad: 1, creado_en: 1}` | parcial `estado in (abierto, en_revision, en_apelacion)` | Bandeja del admin (críticos primero) y medición de plazos |
| `{tipo: 1, creado_en: -1}` | | Listado admin por tipo |
| `{"objetivo.tipo": 1, "objetivo.id": 1}` | | Casos previos sobre el mismo objeto; evita duplicar trabajo |
| `{"objetivo.propietario_id": 1, tipo: 1, estado: 1}` | | Reincidentes (política §5.4: cierre tras N avisos válidos) y casos de un usuario antes de suspender o borrar su cuenta |
| `{reportante_usuario_id: 1, creado_en: -1}` | parcial `reportante_usuario_id` existe | Límite de denuncias por usuario (antiabuso) y "mis reportes" |
| `{contacto_expira_en: 1}` | parcial `contacto_expira_en` existe | Recolector que vacía `contacto` y `descripcion` (no puede ser TTL: un TTL borraría todo el caso) |
| `{expira_en: 1}` | TTL 0 | Retención del registro mínimo |

**Retención**: (1) `contacto` y `descripcion` se vacían al cerrar el caso (`contacto_expira_en = cerrado_en`), salvo `derechos_autor`: hasta `cerrado_en` + 90 días para cubrir el contra-aviso y el plazo de restablecimiento (10-14 días hábiles, política §5.3) `[D, confirmar con abogado]`. (2) El registro mínimo (tipo, códigos, fechas, medida, hash) se borra a los 12 meses del cierre. (3) Casos `menor` con contenido sexual: la comunicación a la autoridad y la conservación de pruebas que imponga la ley (p. ej. NCMEC/18 U.S.C. 2258A en EE. UU. `[C]`) se resuelven **fuera de esta colección** con el procedimiento que fije el abogado; aquí solo queda el caso, el hash y la fecha. El plazo puede ser mayor que 12 meses por obligación legal `[POR COMPLETAR]`.

**Acceso**: solo `rol = admin`. Los listados no devuelven `contacto` ni `descripcion`; el detalle los devuelve y **cada lectura de detalle y cada cambio de estado** deja una fila en `auditoria_admin` (`reporte_ver`, `reporte_resolver`, `reporte_descartar` y las acciones de doc 13 §7 y §8.10, ver §3.15) con `motivo` obligatorio. Los casos `menor` y `contenido_sexual_menores` exigen sesión `elevada` (reautenticación reciente, §3.3). El admin **no escucha ni descarga voces** aunque el caso sea de voz: ve metadatos y puede restablecer o borrar una voz bloqueada (§3.10); ver el proyecto exige `proyecto_ver` con el id del reporte en el motivo. El denunciante autenticado solo ve el estado y el código de resolución de **sus** casos. Crear un reporte tiene rate limit propio en el proxy (06 PRX-04) y no revela si el objetivo existe.

### 3.20 `documentos_legales` (catálogo versionado e inmutable)

**[C1, contrato provisional]** `obligatorio_en`: `ejecucion_inmediata` es condicional (solo donde la ley lo permita) y `mayoria_edad` es un documento propio de `instalacion`. Esquema vigente: `docs/contratos/cloud-mongo-schemas/`.

Una fila por **documento + versión + idioma**. Es la fuente del texto que se muestra y de su hash: el front muestra exactamente el `texto_md` que sirve la API y envía de vuelta el `sha256` que recibió; el servidor solo acepta la **versión vigente exacta** (§3.21). Una versión publicada **no se edita nunca**: un cambio crea una versión nueva (el usuario de Mongo de la app tiene `insert` y `find`, y `update` solo sobre `estado`, `retirado_en` y `reemplazada_por`).

| Campo | Tipo | Notas |
|---|---|---|
| `_id` | string | `<codigo>:<version>:<idioma>` (p. ej. `terminos:2026-11-17.1:es`). |
| `codigo` | string | `terminos` \| `contrato_licencia` \| `uso_aceptable` \| `contenido_moderacion` \| `privacidad` \| `politica_voz` \| `cookies` \| `mayoria_edad` (texto de la casilla 18+) \| `atestacion_voz` (texto que se acepta en cada subida de voz) \| `reembolsos_bajas` (política de reembolsos, cancelación, renovación y bajas) \| `renovacion_automatica` (autorización de cobro recurrente; el texto es una plantilla con precio, periodicidad y fecha del primer cobro, y la fila de aceptación guarda los valores en `ctx`) \| `ejecucion_inmediata` (inicio inmediato y renuncia al desistimiento donde la ley lo permita). |
| `version` | string | `AAAA-MM-DD.n` (fecha de publicación y correlativo). La versión del *paquete* (`acuerdo_version`) es la mayor `version` publicada entre los documentos de aceptación obligatoria. |
| `idioma` | string | `es` \| `en`. Se acepta el texto en el idioma mostrado; cada idioma tiene su propio hash. |
| `texto_md` | string | Texto íntegro en Markdown restringido, <= 200 KB. |
| `sha256` | string | SHA-256 (hex) de los bytes UTF-8 de `texto_md` **canonicalizado** (NFC, saltos de línea `\n`, sin espacios finales, sin BOM). Lo calcula la tubería de publicación (CI) y el servidor lo **recalcula** al insertar; si no coincide, rechaza. |
| `modo` | string | `aceptacion` (casilla o clic) \| `informativo` (se muestra y se registra, sin casilla: p. ej. `cookies` mientras solo haya cookies esenciales). |
| `obligatorio_en` | array | Momentos en que se exige: `registro`, `reaceptacion`, `voz_subida`, `instalacion` (primer arranque del plan gratis anónimo: `mayoria_edad`, `terminos`, `contrato_licencia`, `uso_aceptable`, `privacidad` informativo) y `pago` (al suscribirse a Premium: `terminos`, `contrato_licencia`, `uso_aceptable`, `reembolsos_bajas`, `privacidad` informativo, `renovacion_automatica`, `ejecucion_inmediata`; ver doc 18 §10.9). |
| `estado` | string | `borrador` \| `anunciado` (publicado con fecha futura) \| `vigente` \| `retirado`. |
| `publicado_en`, `vigente_desde` | Date | `vigente_desde` = entrada en vigor (UTC). Hasta entonces el registro sigue usando la versión anterior. |
| `tipo_cambio` | string | `inicial` \| `menor` \| `sustancial` (criterios en doc 09 §14.3). |
| `afecta` | array | Subconjunto de `voz`, `datos`, `derechos`, `licencia`, `precio_limites`, `responsabilidad_jurisdiccion`. Si contiene `voz`, `datos` o `derechos`, el cambio es **siempre** `sustancial` con reaceptación por clic (validación en el dominio). |
| `reemplaza` | string? | `_id` de la versión anterior. |
| `resumen_cambios` | object? | `{es, en}`: <= 1000 caracteres, para el correo y el banner. |
| `cambio_id` | ObjectId? | Campaña asociada en `cambios_documentos`. |
| `creado_por` | ObjectId | Admin (auditoría `legal_publicar`). |
| `v` | int | |

Índices: `{codigo: 1, version: 1, idioma: 1}` **único**; `{codigo: 1, idioma: 1, estado: 1, vigente_desde: -1}` (documento vigente ahora y próximo anunciado); `{sha256: 1}`; `{cambio_id: 1}`.

**Retención**: **indefinida** (hay que poder mostrar, años después, el texto exacto que alguien aceptó); son pocos y de ~50 KB. Se respaldan con el resto. Ningún dato personal.

### 3.21 `aceptaciones` (evidencia append-only)

**[C1, contrato provisional]** `sujeto_tipo`: `usuario` → `cuenta` (y `cuenta_id` en lugar de `usuario_id` en ejemplos); acciones nuevas `pago_confirmado`, `aviso_renovacion_enviado|rebotado|visto`, `instalacion_eliminada`, `cuenta_cerrada`; `ctx.intento_id`; índices parciales de intento y de lápida. Detalle en `docs/contratos/cloud-mongo-schemas/schemas/aceptaciones.schema.json`.

Una fila por **documento presentado** en cada acción. **Nunca se actualiza ni se borra desde la aplicación.** Responde: ¿qué texto exacto (versión + hash) vio este sujeto, cuándo (UTC), en qué idioma y por qué acción? El **sujeto** es un usuario (cuenta Premium) o una **instalación anónima** del plan gratis (`install_id`, doc 18 §7.5); la colección de instalaciones vive en la base de Ferimenty Cloud (18 §5.1).

| Campo | Tipo | Notas |
|---|---|---|
| `_id` | ObjectId | |
| `sujeto_tipo` | string | `usuario` \| `instalacion`. |
| `sujeto_id` | string | `usuario_id` (ObjectId en hex; seudónimo, el correo no se copia aquí) o el `install_id` opaco (128 bits al azar, sin relación con el hardware). |
| `seq` | int | Número correlativo **por sujeto** (1, 2, 3...); sin huecos: el índice único detecta duplicados y la cadena detecta huecos. |
| `documento_codigo`, `version`, `idioma` | string | Referencia a `documentos_legales`. |
| `sha256` | string | Hash del texto exacto mostrado (copiado de `documentos_legales` **y** el que envió el cliente: deben coincidir; si no, se rechaza). Se copia para que la prueba sobreviva aunque el catálogo cambie. |
| `modo` | string | `aceptacion` \| `informativo` (como en el catálogo). |
| `accion` | string | `registro` (alta de cuenta) \| `instalacion` (primer arranque del plan gratis anónimo) \| `pago` (aceptaciones antes de suscribirse a Premium) \| `reaceptacion` (clic ante un cambio) \| `voz_subida` (atestación de una muestra) \| `aviso_enviado` (el correo de cambio salió del proveedor) \| `aviso_rebotado` (el correo no pudo entregarse) \| `aviso_visto` (banner mostrado o primera sesión posterior al aviso) \| `efecto_continuidad` (cambio menor que entró en vigor sin clic; ver doc 09 §14.3) \| `aviso_renovacion_enviado` (el aviso previo a la renovación salió del proveedor de correo; `ctx.mensaje_id_proveedor`, sin dirección) \| `cuenta_cerrada` (marca de cierre; inicia la cuenta atrás de retención) \| `instalacion_eliminada` (marca de cierre de una instalación: botón «Eliminar mi instalación» o 13 meses sin uso [D]; inicia la misma cuenta atrás). |
| `creado_en` | Date | **UTC**, reloj del servidor (`Clock` inyectado; nunca del cliente). |
| `ctx` | object? | Según la acción: `{cambio_id, aviso_numero (1.º aviso o recordatorio), efectiva_desde}` para avisos y continuidad; `{voz_id, muestra_sha256, declaraciones}` para `voz_subida`; `{proveedor_correo, mensaje_id_proveedor}` en `aviso_enviado` (identificador del mensaje, no la dirección); en `pago`, para `renovacion_automatica`: `{plan, monto_minor, moneda, periodicidad, fecha_primer_cobro, descriptor, sha256_texto_mostrado}` (el hash de la plantilla va en `sha256`; este identifica el texto con los importes que vio el usuario). **Sin IP, sin agente de usuario, sin dirección de correo.** |
| `canal` | string | `web` \| `app_local`. |
| `hash_prev`, `hash` | string | **Cadena por sujeto**: `hash = SHA-256(hash_prev + JSON canónico del documento sin el campo hash)`; `hash_prev` de la primera fila = 64 ceros. Hace evidente cualquier edición, borrado o inserción intermedia. |
| `firma` | string? | **Opcional (Post)**: firma Ed25519 del `hash` con una clave de sellado (clave aparte de la de sesión, custodiada fuera de Mongo, 06 ACE-03); la clave pública se publica para verificar constancias. |
| `v` | int | |

```json
{"_id":{"$oid":"66f1a1000000000000000001"},"usuario_id":{"$oid":"66f1a0000000000000000001"},"seq":1,"documento_codigo":"terminos","version":"2026-10-15.1","idioma":"es","sha256":"9a41...e0","modo":"aceptacion","accion":"registro","creado_en":{"$date":"2026-11-02T10:10:00Z"},"ctx":null,"canal":"web","hash_prev":"0000000000000000000000000000000000000000000000000000000000000000","hash":"5be2...71","v":1}
```

Al registrarse se insertan **todas las filas del alta en la misma transacción** que `usuarios` y `credenciales`: `mayoria_edad`, `terminos`, `contrato_licencia`, `uso_aceptable`, `contenido_moderacion`, `privacidad`, `politica_voz` y `cookies` (informativo). Son 8 filas de ~400 bytes.

**Primer arranque del plan gratis (sujeto `instalacion`, `accion = instalacion`)**: se insertan `mayoria_edad`, `terminos`, `contrato_licencia`, `uso_aceptable` y `privacidad` (informativo) en la misma operación que crea la instalación (doc 18 §7.5); `instalaciones.aceptacion_id` apunta a la primera. Al crear una cuenta premium desde la instalación se hace un `registro` nuevo a nombre de la cuenta y la evidencia de la instalación se conserva.

**Al suscribirse (`accion = pago`)**: una fila por documento de la lista `obligatorio_en = pago` (casillas separadas, ninguna premarcada; doc 18 §10.9), con `canal`, versión y SHA-256 del texto mostrado y el `ctx` de precio en `renovacion_automatica`. Sin esas filas no se crea el Checkout. La aceptación de la instalación no sustituye la del pago.

Índices:

| Índice | Opciones | Para qué |
|---|---|---|
| `{sujeto_tipo: 1, sujeto_id: 1, seq: 1}` | **único** | Orden, historial y detección de huecos o duplicados |
| `{sujeto_tipo: 1, sujeto_id: 1, documento_codigo: 1, creado_en: -1}` | | "Última versión aceptada de cada documento" (puerta de reaceptación) |
| `{"ctx.cambio_id": 1, accion: 1, sujeto_id: 1}` | parcial `ctx.cambio_id` existe | Campañas de aviso: quién fue avisado, quién vio, quién reaceptó, quién falta |
| `{documento_codigo: 1, version: 1, accion: 1}` | | Cuántos aceptaron cada versión |
| `{"ctx.voz_id": 1}` | parcial `accion = voz_subida` | Atestación de una voz concreta (ante una denuncia) |

**Inmutabilidad**: la aplicación usa un usuario de Mongo con solo `find` e `insert` sobre `aceptaciones` (patrón de `auditoria_admin`, §3.15); no tiene `update`, `remove` ni `drop`. **No hay TTL**. El borrado por vencimiento lo hace un **recolector** con un rol distinto (`ferimenty_retencion`, solo `remove` sobre esta colección, credencial aparte que solo usa ese proceso), y la cadena se verifica semanalmente (`verificar_cadena`, igual que la auditoría). **Ancla diaria (opcional, Post)**: una vez al día se guarda en `ajustes/ancla_aceptaciones` el SHA-256 de las cabezas de cadena nuevas de ese día y se envía copia al dueño (o un sello de tiempo RFC 3161): demuestra que la colección completa no se reescribió.

**Retención [J]**: durante toda la vida de la cuenta **y 5 años después del cierre** `[POR COMPLETAR: confirmar con abogado]`. Para una **instalación anónima**, «cierre» es `instalacion_eliminada` (botón o 13 meses sin uso [D]) y rige el mismo plazo; la constancia de una instalación se pide con una petición firmada por su clave. California exige conservar la prueba del consentimiento de renovación automática al menos 3 años, o 1 año tras terminar el contrato [SECUNDARIO, doc 22 §2], plazo cubierto por los 5 años.
- *Por qué conservar tras el cierre*: es la prueba para defender o ejercer reclamaciones (aceptación de términos, licencia, declaración de edad, atestación de voz). Base RGPD: interés legítimo (art. 6.1.f) y defensa de reclamaciones (art. 17.3.e); LFPDPPP: conservación por plazos de prescripción.
- *Por qué 5 años*: cubre los plazos de prescripción de acciones contractuales y de responsabilidad civil habituales en la UE (p. ej. 5 años en España y Francia, 3 en Alemania, 6 en el Reino Unido) `[C]`; en México el plazo mercantil general es de 10 años `[C, verificar]`: si el titular se establece en México, el abogado puede subirlo a 10. Más tiempo choca con la limitación del plazo de conservación (RGPD art. 5.1.e). Plazo propuesto, no verificado.
- *Qué queda tras el cierre*: solo `usuario_id` (sin referente: `usuarios` se borra), códigos, versiones, hashes, fechas y la cadena. Ni correo ni nombre de usuario ni IP. **Limitación asumida**: sin esos datos, ante una reclamación el usuario tendrá que acreditar su identidad (p. ej. desde el correo de la cuenta) para que se le asocie su `usuario_id`; el abogado puede decidir guardar un `correo_hmac` (HMAC-SHA-256 con clave de servidor) en la fila `cuenta_cerrada` para poder vincularlo `[D, no incluido por defecto]`.
- *Cuenta atrás*: la saga de borrado (§9.2) inserta la fila `cuenta_cerrada` (o `instalacion_eliminada`) y el recolector borra **todas** las filas de ese sujeto cuando `creado_en` de esa marca + 5 años quede atrás.
- Nota del abogado sobre la **ausencia de IP**: sin IP ni dispositivo, la prueba de que *esta* persona aceptó descansa en la sesión autenticada (correo verificado + contraseña + código por correo), la marca de tiempo del servidor, el hash del texto y la cadena; para una instalación anónima, en la petición firmada con la clave de la instalación. Es una prueba más débil que la que incluye IP. El hash de IP con sal rotativa que el dueño aprobó (doc 18 §10.1, DD-5) es de **24 horas o 7 días** y **no se copia a esta colección** (una sal rotativa no permite identificar después a quien aceptó); si el abogado exige IP, se añadiría `ctx.ip_hash` con migración y se actualizarían privacidad, 06 y 09.

### 3.22 `cambios_documentos` (campañas de cambio)

Una fila por cambio legal anunciado. Coordina el aviso por correo, el banner y la puerta de reaceptación.

| Campo | Tipo | Notas |
|---|---|---|
| `_id` | ObjectId | |
| `documentos` | array | `[{codigo, version}]` (las versiones nuevas, ya en `documentos_legales` con `estado = anunciado`). |
| `tipo` | string | `menor` \| `sustancial` (el más alto de los documentos). |
| `reaceptacion_requerida` | bool | `true` para `sustancial` y siempre si afecta `voz`, `datos` o `derechos`. |
| `anunciado_en` | Date | Inicio del envío de avisos. |
| `plazo_aviso_dias` | int | Mínimo entre el aviso a *cada usuario* y su entrada en vigor: `menor` 15; `sustancial` 30 por defecto (doc 09 §14.3: mínimo seguro 15, ideal 30). |
| `entra_en_vigor` | Date | Fecha global (UTC) = `anunciado_en` + `plazo_aviso_dias` + holgura de envío (por defecto 7 días). Para cada usuario rige `efectiva_desde = max(entra_en_vigor, aviso_enviado + plazo_aviso_dias)` (se guarda en `ctx.efectiva_desde` de `aviso_enviado`). |
| `excepcion_inmediata` | object? | `{motivo_codigo: "obligacion_legal" \| "seguridad"}`: único caso con entrada en vigor inmediata (aviso simultáneo); exige sesión elevada y auditoría. |
| `recordatorios` | array | Fechas de recordatorio: a mitad de plazo y a 7 días de la entrada en vigor (solo `sustancial`). |
| `estado` | string | `programado` \| `enviando` \| `notificado` \| `vigente` \| `cancelado`. |
| `conteos` | object | `{destinatarios, enviados, rebotados, vistos, reaceptados, pendientes}` (agregados; se recalculan desde `aceptaciones`). |
| `creado_por`, `creado_en`, `v` | | Admin (auditoría `legal_cambio_programar`). |

Índices: `{estado: 1, anunciado_en: 1}` parcial `estado in (programado, enviando, notificado)`; `{entra_en_vigor: 1}`. Retención: indefinida (sin datos personales; documenta qué se avisó y cuándo).

**Flujo** (la cola de correo es la de doc 10 §4.4; tipo de correo `aviso_legal`):
1. El admin publica las versiones (`anunciado`) y programa la campaña (`legal_publicar`, `legal_cambio_programar`; sesión elevada).
2. Un trabajo del planificador genera, por usuario activo y verificado, un correo en la cola (outbox, idempotente por `cambio_id + usuario_id + aviso_numero`) y fija `usuarios.terminos.cambio_pendiente`. El envío es por lotes escalonados con prioridad baja y presupuesto diario propio (doc 10 §4.4).
3. Al confirmar el proveedor el envío se inserta `aviso_enviado` (con `efectiva_desde`); si rebota, `aviso_rebotado` y el usuario solo se entera por el banner (no cuenta como aviso por correo: se mantiene el banner y se alarga su plazo hasta que lo vea).
4. En la primera sesión posterior el banner se muestra y se inserta `aviso_visto`.
5. En `efectiva_desde`: `menor` -> fila `efecto_continuidad` en el siguiente inicio de sesión y se actualiza `terminos`; `sustancial` -> si no hay `reaceptacion`, la cuenta queda en **modo restringido** (puede entrar, exportar, descargar y borrar; no puede generar ni usar voces) hasta que acepte (04 §6.2, 06 ACE-08).
6. `vigente_desde` de los documentos pasa a `vigente`; el registro de nuevas cuentas usa desde ese momento las versiones nuevas.

---

### 3.23 `correos_bloqueados` (bloqueo de re-registro)

Impide que un menor detectado (o un baneado por reincidencia) se reinscriba **con el mismo correo** (doc 13 §4.1). Guarda un **HMAC-SHA256 del `correo_normalizado`** con un pepper del servidor (secretos, 06 SEC), nunca un hash simple ni el correo.

```
{ _id, hmac: BinData(32), motivo_codigo: "menor_detectado" | "cierre_por_reincidencia",
  caso_id: ObjectId (reportes._id), creado_en: Date, expira_en: Date }
```

Índices: `{hmac: 1}` **único**; `{expira_en: 1}` **TTL 0**. Retención **24 meses** [J], renovable solo por decisión humana (`bloqueo_correo_alta`/`bloqueo_correo_baja` en `auditoria_admin`); al rotar el pepper se conservan las dos claves hasta que expiren los HMAC. El registro calcula el HMAC y responde igual que uno normal (06 AUT-06) sin crear cuenta; no se registra el intento (EDAD-01). Sin correo ni usuario. Permanece tras el borrado de la cuenta (§9.2) y se reconstruye al restaurar un backup (§11). Solo escribe el servicio de moderación; ninguna ruta de listado devuelve los HMAC.

### 3.24 `huellas_bloqueadas` (huella de muestras de voz dadas de baja)

Cuando una denuncia de voz se resuelve **a favor del denunciante** (`procede`), se conserva el **SHA-256 de la muestra subida** (`voces_referencia.consentimiento.muestra_sha256`) para rechazar la misma muestra si se vuelve a subir (doc 13 §8.7). No se conserva audio ni embedding.

```
{ _id, sha256: string(64 hex), caso_id: ObjectId (reportes._id), creado_en: Date, expira_en: Date }
```

Índices: `{sha256: 1}` **único**; `{expira_en: 1}` **TTL 0** (**24 meses** [J]). `POST /voices` calcula el hash antes de recodificar y, si coincide, responde `409 VOICE_BLOCKED` sin revelar el caso. Limitación: solo detecta el mismo archivo exacto; recodificar lo evade (la comparación por similitud usaría el embedding, dato biométrico, y no se propone en el MVP). Si la denuncia no procede, la huella se elimina. Se reconstruye al restaurar backups (§11).

## 4. Archivos y assets: GridFS frente a disco/volumen

### 4.1 Comparación

| Criterio | GridFS (en Mongo) | Disco / volumen Docker (referencia en Mongo) |
|---|---|---|
| Consistencia con metadatos | Única transacción de BD y backup único | Dos sistemas: hay que cuidar el orden de escritura y huérfanos |
| Memoria | Los chunks compiten por la caché de WiredTiger (0.75-1 GB en un VPS de 16 GB, doc 03 §5) y por RAM de Mongo | Page cache del SO, sin tocar el presupuesto de Mongo |
| Consumidores | Chromium, ffmpeg y el TTS necesitan **rutas de archivo**: habría que extraer a disco igualmente | Acceso directo con rutas; ffmpeg lee y escribe en el sitio |
| Servir al navegador | Pasa por el back y la BD | El proxy (Caddy) sirve con `sendfile`/`X-Accel-Redirect` tras autorizar el back |
| Backups | `mongodump` crece con cientos de MB de PNG/MP4 y tarda más | El dump de BD sigue siendo pequeño (<1 GB [E]); los archivos se respaldan aparte o no |
| Retención por TTL | Borrar un documento GridFS exige borrar `fs.files` y `fs.chunks` | Recolector propio (necesario igual) |
| Soporte en el driver Rust | El soporte de GridFS del driver oficial `mongodb` ha cambiado entre versiones mayores; hay que verificarlo antes de depender de él | `tokio::fs` estándar |
| Tamaños (doc 03 §5) | PNG ~100-300 KB x 30, WAV 60 s ~3 MB (24 kHz mono 16 bit), MP4 10-30 MB | Igual |
| Workers en otro host (futuro, doc 03 §8) | Subirían por mTLS al back en ambos casos | Igual |

### 4.2 Decisión [D]: disco/volumen detrás de un puerto `AlmacenArchivos`

- Volumen Docker `datos` montado en `back` (lectura/escritura) y en `render` (lectura/escritura en su subárbol de trabajo). Mongo guarda solo `assets` (metadatos y `ruta_relativa`).
- **Diseño del puerto**: `AlmacenArchivos { abrir_escritura(clave) -> Escritor; confirmar; leer(ruta); borrar(ruta); existe }`. Adaptador por defecto `AlmacenDisco`; un adaptador `AlmacenS3` (MinIO, Hetzner Object Storage) cabe después sin tocar el dominio, y es el camino si hay varios VPS.
- **Sin deduplicación entre usuarios**: ruta `usuario_id/proyecto_id/<tipo>/<nombre>.<version>.<ext>`. Simplifica el derecho al olvido (borrar el árbol del usuario) y evita fugas por existencia de hash. El `sha256` sirve solo para integridad y caché.
- **Escritura segura**: se escribe a `tmp/<uuid>`, `fsync`, `rename` atómico a la ruta final y **después** se inserta/actualiza el documento en `assets` (`estado: listo`). Si el proceso muere entre ambos pasos queda un archivo sin documento: el recolector de huérfanos lo detecta (archivo con antigüedad > 1 h sin `assets`). Si el documento se insertó antes (`subiendo`), el recolector lo marca `huerfano` pasada la hora.
- **Nombres**: nunca se usa texto del usuario en rutas (solo ids y versiones) para evitar *path traversal*; el adaptador normaliza y rechaza `..`.
- **Entrega**: el back autoriza (`propietario_id == usuario` o admin con auditoría) y responde `X-Accel-Redirect` / cabecera equivalente del proxy a una ruta interna; URL firmadas de corta vida para descargas de video.
- **Cifrado en reposo**: volumen cifrado a nivel de disco (LUKS) en el VPS; las muestras de voz van además en `voces/` con permisos 0600.
- **Cuota de almacenamiento** por usuario (p. ej. 2 GB [E]) calculada sobre `assets.bytes`.

### 4.3 Qué se conserva y por cuánto (resumen; tabla completa en §9.1)

PNG de escena y `art/text`: mientras exista el proyecto (se regeneran desde la spec si faltan). Audio global y `words.json`: mientras exista el proyecto. Clips por escena: se borran al terminar el ensamblado. **Video final: 14-30 días** (doc 03 §7). Muestra de voz: §3.10.

---

## 5. Cola de trabajos con leases

### 5.1 Estados

```mermaid
stateDiagram-v2
    [*] --> en_cola: encolar
    en_cola --> reclamado: claim (findOneAndUpdate)
    reclamado --> corriendo: primer latido
    corriendo --> completado: complete con lease valido
    corriendo --> en_cola: fallo reintentable o lease vencido (backoff)
    reclamado --> en_cola: lease vencido
    corriendo --> fallido: fallo no reintentable
    corriendo --> muerto: intentos agotados
    en_cola --> cancelado: cancelar
    corriendo --> cancelado: cancelar_solicitado y worker confirma
    completado --> [*]
    fallido --> [*]
    cancelado --> [*]
    muerto --> en_cola: admin reencola
```

### 5.2 Operaciones atómicas

Todas son **un solo documento** y por tanto atómicas sin transacción. El `token` y la `epoca` del lease actúan de **fencing**: un worker lento cuyo lease ya venció no puede completar ni latir.

1. **Claim** (el worker envía sus `capacidades`):

```rust
// Pipeline update: calcula epoca e intentos dentro del propio servidor.
let ahora = DateTime::now();
let expira = DateTime::from_millis(ahora.timestamp_millis() + lease_ms);
let filtro = doc! {
    "estado": "en_cola",
    "capacidad": { "$in": &capacidades },
    "visible_desde": { "$lte": ahora },
};
let pipeline = vec![doc! { "$set": {
    "estado": "reclamado",
    "intentos": { "$add": ["$intentos", 1] },
    "lease": {
        "worker_id": worker_id,
        "token": &token_aleatorio,
        "epoca": { "$add": [ { "$ifNull": ["$lease.epoca", 0] }, 1 ] },
        "reclamado_en": ahora, "heartbeat_en": ahora, "expira_en": expira,
    },
    "iniciado_en": { "$ifNull": ["$iniciado_en", ahora] },
}}];
let trabajo = col
    .find_one_and_update(filtro, pipeline)
    .sort(doc! { "puntaje": 1, "_id": 1 })
    .return_document(ReturnDocument::After)
    .await?;
```

   Con `$in` sobre `capacidad` y orden por `puntaje`, MongoDB usa un `SORT_MERGE` sobre el índice `{estado, capacidad, puntaje, _id}`; si el plan no lo hiciera, el repositorio itera por capacidad y toma el menor `puntaje` (pocas capacidades). Se verifica con `explain` en la CI.
   El long-poll lo hace el `back`: si no hay trabajo, espera (change stream o 1-2 s de sondeo) hasta ~25 s y responde vacío.
2. **Heartbeat** cada `lease/3`: `findOneAndUpdate({_id, "lease.token": t, "lease.epoca": e, estado: {$in: [reclamado, corriendo]}}, {$set: {estado: "corriendo", "lease.heartbeat_en": ahora, "lease.expira_en": ahora+lease, progreso}})`. `None` = lease perdido: el worker aborta y descarta resultados. La respuesta incluye `cancelar_solicitado`.
3. **Completar**: mismo filtro de lease; `$set` estado `completado`, `resultado`, `terminado_en`, `expira_en = +30 d`, `lease: null`, `$unset clave_activa`. Los assets ya subidos están en `assets` con `origen {trabajo_id, clave}` único, de modo que un reintento tras un completar perdido es idempotente.
4. **Fallar**: reintentable y `intentos < max_intentos` -> `en_cola`, `visible_desde = ahora + 5 s x 2^intentos` con jitter; `intentos == max_intentos` -> `muerto`; no reintentable -> `fallido`. Ambos terminales hacen `$unset clave_activa` y descuentan `usuarios.cola_en_vuelo`.
5. **Reaper** (planificador, cada 15 s): `updateMany({estado: {$in: [reclamado, corriendo]}, "lease.expira_en": {$lt: ahora}}, [pipeline])` que vuelve a `en_cola` (o `muerto` si `intentos >= max_intentos`) y conserva `lease.epoca` (el siguiente claim la incrementa y así invalida al worker fantasma). Solo lo ejecuta la instancia que tenga el lease `ajustes/lider_planificador`.
6. **Cancelar**: `en_cola` -> `cancelado` directo (filtro por estado); `reclamado/corriendo` -> `$set cancelar_solicitado: true` (cooperativo, vía `CancellationToken` en el worker).
7. **Duraciones de lease** por tipo [E]: guion/escena LLM 60 s (latido por lote de tokens), TTS y alineación 90 s, captura 60 s, ensamblado 180 s. El latido es obligatorio aunque el trabajo sea largo.

### 5.3 Encolado y exclusión

Encolar es una **transacción** corta (§6.2): (a) `findOneAndUpdate` en `usuarios` con `cola_en_vuelo: {$lt: tope}` y `$inc`; (b) `insertOne` en `trabajos` (el índice único de `clave_activa` rechaza duplicados con `E11000`, que el repositorio traduce a `EtapaYaEnCurso`); (c) `proyectos.trabajo_activo_id`. Si algo falla, la transacción revierte el contador.

### 5.4 Estimación de espera y justicia

El front muestra `espera = tokens_en_cola_delante / tok_s_agregados + tiempo_propio` (doc 03 §4). `tokens_en_cola_delante` = agregación sobre `{estado: "en_cola", puntaje: {$lt: mi_puntaje}}` sumando `coste_estimado.tokens` (usa el índice de reclamo). La **cuota blanda** (doc 03 §7) no rechaza: al encolar, si los créditos de las últimas 24 h (`uso_eventos`) superan el umbral, `prioridad` pasa a baja y el planificador calcula un `puntaje` mayor. El tope duro (429) se consulta en `cuotas_uso`.

---

## 6. Transacciones y atomicidad

### 6.1 Regla general

1. **Preferir operaciones de un documento**: son atómicas y baratas. Casi todo el modelo está diseñado para eso (claim, latido, rotación de refresh, consumo de token, contadores `$inc`).
2. **Transacción multi-documento solo donde hay invariantes entre colecciones**, cortas (< 1 s), con `with_transaction` y reintento ante `TransientTransactionError` / `UnknownTransactionCommitResult` (el helper del crate lo envuelve; el cierre debe ser idempotente). Requieren el replica set (§0).
3. **Sin transacciones largas ni que abarquen I/O externo** (LLM, disco, correo). El patrón es *outbox*: la transacción escribe el estado y un trabajo `enviar_correo` o `limpiar_assets`; un worker hace el efecto externo después.
4. **Concurrencia de ediciones**: `rev` optimista (§1). Las etapas escriben con `$set` por campo o con arrayFilters (`escenas` ya son documentos separados, por lo que no hay `timeline.nodos.$[n]`).

### 6.2 Dónde se usa transacción

| Caso | Documentos | Motivo |
|---|---|---|
| Registro | `usuarios` + `credenciales` + `tokens_verificacion` | Sin cuentas sin credencial ni al revés |
| Cambio de contraseña / recuperación | `credenciales` + `sesiones` (revocar todas) + consumo de token | Atomicidad de seguridad |
| Cambio de correo confirmado | `usuarios` + consumo de `tokens_verificacion` | Unicidad del correo nuevo (el índice único decide) |
| Aprobar guion | `guiones` + `proyectos.estado` | Coherencia de estado |
| Encolar trabajo | `usuarios.cola_en_vuelo` + `trabajos` + `proyectos.trabajo_activo_id` | Tope por usuario y exclusión |
| Completar etapa que cambia de estado el proyecto | `trabajos` + `proyectos.estado` + `uso_eventos` + `cuotas_uso` | Cobro exactamente una vez |
| Crear proyecto | `proyectos` + `guiones` | Documentos hermanos |
| Reordenar escenas | `escenas` (varias) | Orden consistente |

No se usan transacciones para: claim, latido, reaper, eventos de progreso, auditoría, y borrado de cuenta (§9.2: es una saga idempotente porque una transacción con miles de documentos y archivos no es viable).

### 6.3 Contadores con tope sin transacción

`usuarios.cola_en_vuelo`: `findOneAndUpdate({_id, cola_en_vuelo: {$lt: 3}}, {$inc: {cola_en_vuelo: 1}})`; si devuelve `None`, el usuario llegó al tope. Decrementos al terminar. La deriva (cuenta caída a mitad) se corrige con un trabajo de reconciliación nocturno: recalcula contando `trabajos` activos por usuario.

### 6.4 Unicidad

La unicidad se garantiza **siempre con índices únicos** (correo, usuario, `clave_activa`, `(trabajo_id, clave)` de assets) y se traduce el `E11000` a errores del dominio. No se confía en "comprobar y luego insertar".

---

## 7. Validación JSON Schema de Mongo

Se aplica con `createCollection` / `collMod` desde las migraciones (§12). Mongo implementa un subconjunto de JSON Schema (`bsonType`, `required`, `enum`, `pattern`, `minimum`, `maxItems`...; sin `$ref`). Los validadores viven como archivos `esquemas/<coleccion>.json` incluidos en el crate (`include_str!`) y también se usan en las pruebas.

`usuarios`:

```js
db.runCommand({
  collMod: "usuarios",
  validator: { $jsonSchema: {
    bsonType: "object",
    required: ["correo","correo_normalizado","usuario","usuario_normalizado","rol","estado","terminos","creado_en","v"],
    additionalProperties: false,
    properties: {
      _id: { bsonType: "objectId" },
      correo: { bsonType: "string", maxLength: 254 },
      correo_normalizado: { bsonType: "string", maxLength: 254, pattern: "^[^@\\s]+@[^@\\s]+$" },
      usuario: { bsonType: "string", pattern: "^[A-Za-z0-9_.-]{3,24}$" },
      usuario_normalizado: { bsonType: "string", pattern: "^[a-z0-9_.-]{3,24}$" },
      rol: { enum: ["usuario","admin"] },
      estado: { enum: ["pendiente_verificacion","activo","suspendido","eliminando"] },
      correo_verificado_en: { bsonType: ["date","null"] },
      terminos: { bsonType: "object", required: ["acuerdo_version","aceptado_en","mayoria_declarada","aceptacion_id"],
                  properties: { acuerdo_version: { bsonType: "string" }, aceptado_en: { bsonType: "date" },
                                mayoria_declarada: { enum: [true] }, aceptacion_id: { bsonType: "objectId" },
                                cambio_pendiente: { bsonType: ["object","null"] } },
                  additionalProperties: false },
      preferencias: { bsonType: "object" },
      limites: { bsonType: ["object","null"] },
      cola_en_vuelo: { bsonType: "int", minimum: 0, maximum: 10 },
      ultimo_acceso_dia: { bsonType: ["date","null"] },
      suspension: { bsonType: ["object","null"] },
      eliminacion: { bsonType: ["object","null"] },
      creado_en: { bsonType: "date" }, actualizado_en: { bsonType: "date" },
      v: { bsonType: "int", minimum: 1 }
    }
  }},
  validationLevel: "strict", validationAction: "error"
});
```

> `additionalProperties: false` en las colecciones de datos personales **impide** que alguien (o un bug) añada campos nuevos con datos personales sin pasar por una migración revisada.

`trabajos`:

```js
db.runCommand({
  collMod: "trabajos",
  validator: { $jsonSchema: {
    bsonType: "object",
    required: ["tipo","capacidad","usuario_id","proyecto_id","estado","prioridad","puntaje",
               "intentos","max_intentos","visible_desde","encolado_en","v"],
    properties: {
      tipo: { enum: ["guion_generar","guion_criticar","voz_sintetizar","voz_alinear","beats_planificar",
                     "escena_generar","escena_capturar","ensamblar","enviar_correo","limpiar_assets"] },
      capacidad: { enum: ["llm-4b","llm-8b-commercial","tts","render","cpu"] },
      estado: { enum: ["en_cola","reclamado","corriendo","completado","fallido","cancelado","muerto"] },
      prioridad: { bsonType: "int", minimum: 0, maximum: 4 },
      puntaje: { bsonType: ["double","int","long"] },
      intentos: { bsonType: "int", minimum: 0 },
      max_intentos: { bsonType: "int", minimum: 1, maximum: 5 },
      visible_desde: { bsonType: "date" },
      clave_activa: { bsonType: "string", maxLength: 80 },
      lease: { bsonType: ["object","null"],
               required: ["worker_id","token","epoca","expira_en"],
               properties: { worker_id: { bsonType: "objectId" }, token: { bsonType: "string" },
                             epoca: { bsonType: "int", minimum: 1 }, expira_en: { bsonType: "date" } } },
      cancelar_solicitado: { bsonType: "bool" }
    }
  }},
  validationLevel: "strict", validationAction: "error"
});
```

`escenas` (forma general de la spec; la validación profunda con el JSON Schema del doc 02 §6.2 es en Rust):

```js
db.runCommand({
  collMod: "escenas",
  validator: { $jsonSchema: {
    bsonType: "object",
    required: ["proyecto_id","propietario_id","orden","etiqueta","spec","spec_hash","estado","version_actual","rev","v"],
    properties: {
      orden: { bsonType: ["int","long"] },
      etiqueta: { bsonType: "string", pattern: "^s[0-9]{2,3}$" },
      estado: { enum: ["pendiente","spec_lista","compilada","validada","capturada","degradada","error"] },
      spec: { bsonType: "object",
              required: ["scene_id","duration","template","phase","bg","title","hero","camera","transition_in"],
              properties: {
                duration: { bsonType: ["double","int"], minimum: 1.5, maximum: 8 },
                aspect: { enum: ["9:16","16:9"] },
                phase: { enum: ["gancho","concepto","mecanismo","ejemplo","peligro","cierre"] },
                cast: { bsonType: "array", maxItems: 2 },
                props: { bsonType: "array", maxItems: 3 },
                camera: { bsonType: "object", properties: {
                  move: { enum: ["none","push-in","pull-out","pan-left","pan-right","drift-up","drift-down","shake-soft"] },
                  amount: { enum: [1,2,3] } } }
              } },
      spec_hash: { bsonType: "string", minLength: 64, maxLength: 64 },
      version_actual: { bsonType: "int", minimum: 1 },
      fragmento_svg: { bsonType: ["string","null"], maxLength: 20000 }
    }
  }},
  validationLevel: "strict", validationAction: "error"
});
```

`voces_referencia`: obliga `tipo`; si `tipo = propia`, `consentimiento` con `es_voz_propia_o_autorizada: true` y `atestacion`; si `tipo = incluida`, `genero`, `idioma_voz`, `licencia`, `fuente`, `atribucion_texto`, `requiere_atribucion` y **sin** `consentimiento` ni `atestacion` (rama `oneOf`; el ejemplo muestra la rama `propia`):

```js
validator: { $jsonSchema: { bsonType: "object",
  required: ["tipo","propietario_id","estado","muestra_asset_id","consentimiento","atestacion","retencion","creado_en"],   // rama tipo = "propia"
  properties: {
    tipo: { enum: ["propia"] },
    estado: { enum: ["procesando","lista","rechazada","bloqueada","por_borrar"] },
    atestacion: { bsonType: "object", additionalProperties: false,
      required: ["texto_version","texto_sha256","idioma","aceptado_en","declaraciones","aceptacion_id"],
      properties: { texto_version: { bsonType: "string" }, texto_sha256: { bsonType: "string", pattern: "^[0-9a-f]{64}$" },
        idioma: { enum: ["es","en"] }, aceptado_en: { bsonType: "date" }, aceptacion_id: { bsonType: "objectId" },
        declaraciones: { bsonType: "array", minItems: 5, maxItems: 5 } } },
    consentimiento: { bsonType: "object", additionalProperties: false,
      required: ["texto_version","aceptado_en","muestra_sha256","es_voz_propia_o_autorizada","finalidad","alcance"],
      properties: {
        texto_version: { bsonType: "string" }, aceptado_en: { bsonType: "date" },
        muestra_sha256: { bsonType: "string", pattern: "^[0-9a-f]{64}$" },
        es_voz_propia_o_autorizada: { enum: [true] },
        finalidad: { enum: ["sintesis_de_voz_del_propio_usuario"] },
        alcance: { enum: ["solo_este_usuario"] } } },
    retencion: { bsonType: "object", required: ["expira_en"] }
  } } }
```

Resto (tabla; mismo patrón: `required`, `enum`, longitudes, `additionalProperties: false` donde hay datos de usuario):

| Colección | Reglas clave del validador |
|---|---|
| `credenciales` | `tipo` enum (`contrasena`, `totp`); `hash` string con prefijo `$argon2id$` (solo `contrasena`); `fallos_consecutivos` int >= 0 |
| `sesiones` | `token_actual_hash` 64 hex; `tokens_previos` maxItems 3; `expira_en` date obligatorio |
| `tokens_verificacion` | `proposito` enum (`codigo_acceso`, `verificar_correo`, `recuperar_contrasena`, `cambiar_correo`); `expira_en` obligatorio; `envios` <= 10; `intentos` 0-5 |
| `proyectos` | `nombre` 1-120; `idea` <= 2000; `duracion_objetivo_seg` 20-180; `aspecto` enum; `estado` enum; `rev` int |
| `guiones` | `versiones` maxItems 20; `texto` <= 20 000; `feedback.score` 0-10 |
| `escena_versiones` | `html` <= 200 000; `origen` enum; `version` >= 1 |
| `assets` | `tipo` enum; `bytes` >= 0; `almacen.ruta_relativa` sin `..` (`pattern: "^[A-Za-z0-9_./-]+$"`) |
| `eventos_progreso` | `tipo` enum; `mensaje_clave` pattern `^[a-z0-9_.]+$`; `expira_en` obligatorio |
| `anuncios` | `severidad` y `audiencia` enum; `contenido.es.titulo` <= 120 |
| `auditoria_admin` | `motivo` 3-300 obligatorio; `hash` 64 hex; `expira_en` obligatorio |
| `documentos_legales` | `codigo`, `idioma`, `modo`, `estado`, `tipo_cambio` enum; `version` pattern `^\d{4}-\d{2}-\d{2}\.\d+$`; `sha256` 64 hex; `texto_md` <= 200 000; `additionalProperties: false` |
| `aceptaciones` | `sujeto_tipo` (`usuario`/`instalacion`), `sujeto_id`, `seq` (int >= 1), `documento_codigo`, `version`, `idioma`, `sha256` (64 hex), `modo`, `accion` (enum cerrado), `creado_en`, `hash_prev` y `hash` (64 hex) obligatorios; `ctx` sin campos de IP, agente ni correo (`additionalProperties: false` con lista explícita); la prueba de esquema falla si aparece `ip`, `user_agent` o `correo` |
| `cambios_documentos` | `tipo`, `estado` enum; `plazo_aviso_dias` >= 15 (mínimo duro); `tipo = sustancial` usa 30 por defecto y solo baja a 15-29 con `motivo` registrado, salvo `excepcion_inmediata`; `entra_en_vigor` obligatorio |
| `correos_bloqueados`, `huellas_bloqueadas` | `hmac` 32 bytes / `sha256` 64 hex; `motivo_codigo` enum; `expira_en` obligatorio; `additionalProperties: false` |
| `reportes` | `tipo`, `estado`, `prioridad`, `origen` enum; `motivo_codigo` enum por tipo; `contacto.relacion` enum (incluye `representante`); `contranotificacion.texto` <= 1500; `descripcion` <= 1000; `contacto.correo` <= 254; `objetivo.tipo` enum; `expira_en` obligatorio; `additionalProperties: false` (contiene datos personales del denunciante) |

---

## 8. Índices: reglas y verificación

- Todo listado y toda consulta del código tiene un índice que la cubre; las pruebas de integración ejecutan `explain` y fallan si aparece `COLLSCAN` en consultas marcadas como "calientes" (reclamo, listado de proyectos, escenas por proyecto, sesión por token).
- Orden de campos: igualdad, luego orden, luego rango (ESR). Los listados usan **paginación por keyset** (`actualizado_en`, `_id`), no `skip`.
- Los índices parciales se usan para estados raros (`en_cola`, `borrado`, `eliminando`) y reducen RAM.
- Los índices **TTL** son siempre sobre un campo `expira_en` (`expireAfterSeconds: 0`): la fecha la decide la aplicación al escribir, así se cambian las políticas sin recrear índices. El monitor del TTL de Mongo corre cada 60 s; no es un reloj preciso.
- Los índices se declaran en código (`indices.rs`) y se aplican con `createIndexes` (idempotente) desde las migraciones, con `collation` simple (se normaliza el texto en el dominio en vez de depender de collations).

## 9. Retención y borrado (derecho al olvido)

### 9.1 Retención por colección

| Dato | Retención | Mecanismo |
|---|---|---|
| Cuenta sin verificar | 7 días desde `creado_en` | Recolector (borra `usuarios`, `credenciales`, tokens en transacción) |
| `tokens_verificacion` | 1 h (recuperar) / 24 h | TTL `expira_en` |
| `sesiones` | Usuario: 14 días absolutos; 24 h de inactividad. Admin: 8 h absolutas; 60 min de inactividad (06 AUT-03, ADM-09) | TTL + comprobación en app; revocadas se purgan por TTL al llegar su `expira_en` |
| Proyecto borrado por el usuario | Papelera 7 días | Recolector: borra proyecto, guion, escenas, versiones, assets |
| Proyectos activos | Mientras exista la cuenta; aviso a los 12 meses sin acceso y borrado a los 18 [E] | Recolector con aviso por correo |
| `escena_versiones` | Últimas 10 por escena | Poda en escritura |
| `assets` PNG/audio/words | Con el proyecto | Recolector |
| Clips intermedios | Al terminar el ensamblado (+1 h) | Recolector |
| `video_final` | 14-30 días [D: 21 por defecto, configurable en `ajustes`] | `assets.expira_en` -> recolector (no TTL directo) |
| `voces_referencia` (`tipo = propia`) | 180 días tras último uso, o antes si el usuario la borra. Las `incluida` no caducan ni se borran con cuentas | Recolector con aviso a los 150 días; filtra por `tipo = propia` |
| `assets` `retenido` (video con voz denunciada) | Hasta el cierre del caso; `expira_en` congelado, tope 60 días (doc 13 §8.4) | Liberación o borrado por decisión humana; el recolector lo ignora |
| `correos_bloqueados` | 24 meses [J] | TTL `expira_en` (renovable solo por decisión humana) |
| `huellas_bloqueadas` | 24 meses [J] | TTL `expira_en` |
| `reportes`: `contranotificacion.texto` | Cierre del caso + 90 días | Recolector sobre `texto_expira_en` |
| `usuarios` en `suspendido_menor` | Tope de 72 h (verificación humana en <= 24 h objetivo) | Planificador: al vencer pasa a `eliminando` con `inmediata = true`, salvo reversión explícita |
| `trabajos` terminados | 30 días | TTL |
| `eventos_progreso` | 48 h | TTL |
| `uso_eventos` | 35 días | TTL |
| `cuotas_uso` | 13 meses | TTL |
| `auditoria_admin` | 12 meses | TTL |
| `anuncios` | 30 días tras `hasta` | TTL |
| `borrados` completados | 60 días | TTL |
| `documentos_legales`, `cambios_documentos` | Indefinida (sin datos personales) | Ninguno |
| `aceptaciones` | Vida de la cuenta o de la instalación + **5 años tras el cierre o la eliminación** [J, POR COMPLETAR: abogado] | Recolector con rol de retención propio (sin TTL; §3.21) |
| `reportes`: `contacto` y `descripcion` | Al cerrar el caso (90 días tras el cierre en `derechos_autor`) | Recolector sobre `contacto_expira_en` (vacía los campos) |
| `reportes`: registro mínimo | 12 meses tras el cierre [POR COMPLETAR: abogado; casos `menor` pueden requerir más por ley] | TTL `expira_en` |

**Por qué no TTL directo en `assets`, `voces_referencia` ni `proyectos`**: un TTL borra el documento pero no el archivo, y dejaría archivos huérfanos con datos del usuario. El **recolector** (en `back`, tarea del planificador con lease de líder) hace: marcar `por_borrar` -> borrar archivo -> borrar documento; es reanudable e idempotente. Un TTL solo se usa donde el documento no tiene efectos laterales.

### 9.2 Derecho al olvido (borrado de cuenta)

1. **Solicitud** (usuario autenticado + reautenticación): `usuarios.estado = eliminando`, `eliminacion.ejecutar_en = ahora + 7 días`, **revocar todas las sesiones**, cancelar trabajos activos, `borrados` en `programado`. La cuenta deja de aparecer en listados y de poder generar. Correo de confirmación con enlace de **cancelación** (token `cancelar_eliminacion`, 7 días).
2. **Gracia de 7 días** para arrepentirse (se explica en la interfaz). El usuario puede pedir **borrado inmediato** (se salta la gracia). **Menor detectado** (doc 13): `estado = suspendido_menor` (sin gracia ni enlace de cancelación) y, tras la verificación o a las 72 h, `eliminando` con `eliminacion.inmediata = true`, `borrados.motivo = menor_detectado` y alta en `correos_bloqueados`.
3. **Ejecución** (planificador; saga idempotente; cada paso se marca en `borrados.pasos`): trabajos (cancelar y borrar) -> archivos de `assets` del usuario (se borra el árbol `usuario_id/` y `voces/<usuario_id>/`) -> `voces_referencia` -> `escena_versiones` -> `escenas` -> `guiones` -> `proyectos` -> `eventos_progreso` -> `sesiones` y `tokens_verificacion` -> `uso_eventos`, `cuotas_uso`, `anuncios_descartes` -> `reportes` (solo se anonimiza `reportante_usuario_id` y se vacía `contacto` de los casos que presentó; los casos sobre su contenido permanecen, ver punto 4) -> `credenciales` -> **`aceptaciones`: NO se borran; se inserta la fila `cuenta_cerrada`** (inicia la cuenta atrás de 5 años) -> **`usuarios`** (último, así el borrado se puede reanudar).
4. **Qué permanece** (y por qué, sin datos que identifiquen):
   - `auditoria_admin` con `objetivo.id` (ObjectId sin referente tras el borrado) hasta 12 meses: interés legítimo de seguridad. Los `motivo` no deben llevar datos personales (validación por convención y guía al admin).
   - `reportes` sobre su contenido (`objetivo.propietario_id` sin referente tras el borrado) hasta su `expira_en` (12 meses tras el cierre): obligación de moderación y defensa legal; sin contenido denunciado ni contacto.
   - `aceptaciones` (evidencia de qué texto se aceptó, cuándo y con qué hash; solo `usuario_id` sin referente, versiones, hashes y fechas) durante 5 años tras el cierre [J]: defensa de reclamaciones (RGPD art. 17.3.e). Debe decirse en la política de privacidad.
   - `borrados` (lápida, `usuario_id`) 60 días.
   - `correos_bloqueados` (HMAC, sin correo) y `huellas_bloqueadas` (SHA-256 de muestra) 24 meses [J]: evitan el re-registro de un menor y la resubida de una voz dada de baja; deben figurar en la política de privacidad.
   - Casos `menor` en `reportes` (mínimo, sin contacto) y la fila de `auditoria_admin`, según su retención.
   - Registros de logs de la app: usan `usuario_id` y nunca correo; rotan a 14-30 días (doc 06).
5. **Backups** (§11): los datos borrados persisten en copias hasta que rotan (máx. 35 días). Si se **restaura** un backup, se ejecuta primero el paso "reaplicar lápidas": recorre `borrados` (restaurada y la actual) y vuelve a borrar esos `usuario_id` antes de reabrir el servicio.
6. **Terceros**: no hay (todo el proceso es local, doc 03). El envío de correo transaccional (API HTTPS del proveedor, pendiente de decidir) solo ve el correo y el contenido del mensaje (incluido el código de acceso) en el momento del envío; el proveedor elegido debe tener retención corta (doc 06).
7. **Exportación** (portabilidad): `GET /me/exportacion` genera un ZIP con correo, usuario, preferencias, proyectos (guion, specs JSON), los videos vigentes y la carpeta `legal/`: `aceptaciones.json` (todas sus filas de `aceptaciones`, con la cadena de hashes), `constancia.txt` (la misma constancia que `GET /me/aceptaciones/constancia`) y `documentos/<codigo>-<version>-<idioma>.md` (el texto exacto de cada versión aceptada, para que pueda recalcular los hashes). Es parte del derecho de acceso (RGPD art. 15). Es un trabajo `cpu`; el ZIP vive 24 h.

### 9.3 Suspensión y borrado por el admin

El admin puede suspender (`estado = suspendido`; sesiones revocadas) o iniciar el mismo borrado de cuenta (acción `usuario_eliminar` auditada, mismo saga sin gracia opcional). **No** puede ver contraseñas, escuchar voces ni descargar contenido sin dejar `proyecto_ver` en la auditoría con motivo.

## 10. Minimización de datos

**[C1, contrato provisional]** «No se persiste IP» se matiza por DD-5: solo un HMAC con sal rotativa (24 h; 7 d en referidos) en `senales_tmp`, nunca la IP.

| Qué | Decisión |
|---|---|
| Datos personales | Solo `correo` y `usuario` (+ `correo_normalizado`/`usuario_normalizado`, derivados). Todo lo demás son datos internos. |
| Edad | No se guarda fecha de nacimiento ni edad; solo `usuarios.terminos.mayoria_declarada` (booleano) con versión y fecha de aceptación (doc 09 §5-§6). |
| IP | **No se persiste** (ni en sesiones, ni en consentimientos de voz, ni en auditoría ni en `reportes`). El rate limit y el bloqueo por abuso viven en el proxy con ventanas en memoria. Los logs del proxy se rotan a <= 14 días y se anonimizan. |
| Agente de usuario | Solo una clase gruesa ("Chrome / macOS") para que el usuario reconozca sus sesiones. |
| Último acceso | Granularidad de día. |
| Correo fuera de `usuarios` | No se copia a otras colecciones, ni a logs, ni a `entrada` de trabajos. `enviar_correo` guarda `usuario_id` y plantilla; la dirección se resuelve al enviar. Excepción: `tokens_verificacion.correo_destino` (cambio de correo), vive <= 24 h. |
| Contenido del usuario | Ideas, guiones, voces y videos se tratan como contenido: no se registran en logs, no se usan para entrenar ni evaluar, no se envían a terceros. Un campo de texto libre puede incluir datos personales sin querer; por eso se borra todo con el proyecto/cuenta. |
| Aceptaciones | Se guarda **qué texto exacto (versión + hash SHA-256), cuándo (UTC), en qué idioma y por qué acción**, nada más: **sin IP, sin agente de usuario, sin dirección de correo**. Es un dato de cumplimiento; ver nota del abogado en §3.21 sobre el valor probatorio sin IP. |
| Voz | Dato sensible: consentimiento (atestación por muestra con marca de tiempo, versión y hash del texto y hash de la muestra; sin IP), retención corta, sin acceso del admin (§3.10). |
| Denuncias | `reportes` guarda ids, códigos y hashes, nunca el contenido; el correo del denunciante solo si pide respuesta y se vacía al cerrar (§3.19). |
| Mensajes de error y eventos | Sin texto del usuario ni correos (claves de i18n + números). |
| Analítica | Solo contadores agregados (`cuotas_uso`); sin trackers de terceros. |
| Pseudonimización | Auditoría, uso y logs usan `usuario_id` (ObjectId), nunca correo ni usuario. |
| Cifrado | Disco cifrado (LUKS), **TLS obligatorio entre todos los contenedores** (mTLS con la CA interna, doc 04 §1.2) y **Mongo con `requireTLS` y certificado de cliente** (doc 06 TLS-09), backups cifrados. Secreto TOTP del admin (y de usuarios si se activa el factor voluntario, AUT-13): cifrado a nivel de campo con clave en el entorno, fuera de Mongo. |
| Prohibido | Campos nuevos con datos personales exigen revisión: el validador `additionalProperties: false` en `usuarios` lo obliga a pasar por migración. |

## 11. Backups y restauración

**[C1, contrato provisional]** Journal externo **append-only** (almacenamiento con bloqueo de objetos y credenciales de solo añadir) donde se espeja cada revocación, lápida de `aceptaciones`, reembolso `exitoso` y evento aplicado. Restauración (H-11): entorno aislado → reaplicar el journal posterior a `backup_ts` → arrancar en `modo_restauracion` (sin tickets ni leases) → reconciliación completa → publicar `rev_epoch = max + 1` → reabrir. RPO 24 h y RTO 2 h son propuestas de doc 20. Las copias de `integridad_obs` rotan en ≤ 35 días o excluyen esos campos (PD-9, pendiente).

- **Qué**: `mongodump --oplog --gzip` del replica set de un nodo (instantánea consistente) cada noche (02:00 UTC), más **antes** de cada migración. Tamaño esperado < 1 GB [E] (el contenido pesado es disco, no BD).
- **Archivos**: solo `voces/` (muestras y derivados) y, opcional, vídeos finales vigentes. No se respaldan PNG, clips ni audios intermedios: se regeneran desde la spec y el guion (coste de cómputo aceptado; ver riesgos §14).
- **Destino**: contenedor `backup` (cron) -> `restic`/`age` cifrado hacia almacenamiento externo (S3 compatible o Storage Box) con credenciales de solo escritura (`append-only`). Clave de cifrado fuera del VPS.
- **Retención**: 7 diarias + 4 semanales, nada más antiguo de 35 días (sin copias mensuales ni anuales), para que el derecho al olvido se cumpla por completo en <= 35 días tras el borrado. Las copias van cifradas. [D]
- **Objetivos [E]**: RPO 24 h; RTO 2 h.
- **Pruebas**: restauración de prueba mensual en un contenedor limpio con verificación automática (conteos, `validate`, ejecución de "reaplicar lápidas"); alerta si falla el backup nocturno o si el último tiene > 26 h.
- **Bloqueos tras restaurar**: `correos_bloqueados`, `huellas_bloqueadas` y `borrados` se incluyen en los backups; al restaurar se **unen con los actuales** y se reaplican (lápidas de cuentas y voces, bloqueos de voz) antes de reabrir (doc 13 §4.3). Las claves por archivo de voces borradas criptográficamente no se restauran.
- **Orden de restauración**: restaurar BD -> reaplicar lápidas (§9.2.5) -> reconstruir índices (`createIndexes`) -> reencolar trabajos `reclamado/corriendo` (los leases vencen solos) -> reabrir el proxy.
- **Accesos**: la clave y las credenciales del backup no están en el contenedor `back`; el admin de la app no las ve.

## 12. Migraciones

- **Registro**: colección `migraciones` (`_id` = `NNNN_descripcion`, ordenadas lexicográficamente). Cada migración es una función Rust `up(&Database)` **idempotente** (se puede ejecutar dos veces sin dañar) con `checksum` de su definición; si el checksum de una ya aplicada cambia, el arranque falla.
- **Ejecución**: al arrancar `back` (o con `ferimenty-migrar` en un contenedor de un solo uso en el despliegue), tras tomar el **bloqueo** `migraciones/_id: "bloqueo"` (`findOneAndUpdate` con lease de 10 min) para que dos instancias no migren a la vez. El resto de instancias esperan o arrancan en modo lectura según `ajustes.modo_mantenimiento`.
- **Qué incluye una migración**: `createCollection`/`collMod` con validador, `createIndexes`, transformaciones de datos por lotes (`updateMany` con pipeline, por tandas de 1000 y con `v` como marca de progreso), semillas (`ajustes`, primer admin).
- **Primer admin**: no hay registro de admin. Se crea con el subcomando `ferimenty-admin crear --correo ... --usuario ...` (pide la contraseña por terminal y genera el secreto TOTP del factor extra, que se muestra una sola vez), que inserta `usuarios`+`credenciales` (`contrasena` y `totp`) con `rol: admin` y `correo_verificado_en`. El rol solo se cambia por la vista admin (auditado) o por ese comando.
- **Estrategia expandir / contraer** (despliegue sin parada):
  1. *Expandir*: añadir el campo nuevo (opcional) y el índice; el código lee ambos formatos.
  2. *Migrar*: rellenar documentos antiguos por lotes; `v` sube.
  3. *Contraer*: en un despliegue posterior, endurecer el validador (`required`) y eliminar el campo viejo.
  El nivel `validationLevel: moderate` se usa solo durante la fase 2 y se vuelve a `strict`.
- **Lectura perezosa**: el repositorio acepta `v` anteriores y los eleva en memoria (`serde` con valores por defecto o `From<DocV1> for DocV2`), útil para cambios pequeños.
- **Sin migraciones "down"**: la vuelta atrás es restaurar el backup previo a la migración (§11). Cada migración peligrosa debe documentar su plan de reversa.
- **Pruebas**: cada migración tiene una prueba con un volcado de ejemplo del esquema anterior (testcontainers con una imagen de MongoDB).
- **Índices grandes**: la creación es en línea desde MongoDB 4.2; se programa en horas valle.

---

## 13. Crate de Rust sugerido y mapeo a puertos

### 13.1 Ubicación en el workspace (doc 01 §6.1)

```
ferimenty/
  crates/
    ferimenty-dominio/            # entidades, estados, errores, specs (sin bson ni mongodb)
    ferimenty-aplicacion/         # orquestador y PUERTOS (traits)
    ferimenty-adaptador-mongodb/  # <- este documento
    ferimenty-almacen-archivos/   # AlmacenDisco (y luego AlmacenS3)
    ferimenty-adaptadores-ia/     # llama.cpp, TTS, alineador, Chromium, ffmpeg
    ferimenty-api/                # axum
    ferimenty-worker/             # ai-orchestrator (claim/heartbeat/complete)
    ferimenty-admin-cli/          # primer admin, migraciones manuales
```

`ferimenty-adaptador-mongodb`:

```
src/
  lib.rs
  conexion.rs        # Cliente, opciones (retryWrites, majority), helper con_transaccion()
  docs/              # structs *Doc con serde+bson (ObjectId, DateTime), From<->dominio
  repos/
    usuarios.rs  credenciales.rs  sesiones.rs  tokens.rs
    proyectos.rs  guiones.rs  escenas.rs  versiones.rs
    assets.rs  voces.rs  cola.rs  eventos.rs  workers.rs
    anuncios.rs  auditoria.rs  cuotas.rs  borrados.rs  ajustes.rs
  esquemas/          # *.json (validadores), include_str!
  indices.rs         # definición declarativa de índices
  migraciones/       # 0001_inicial.rs, 0002_...
  errores.rs         # E11000 -> Duplicado, etc.; mapeo a FerimentyError
tests/               # integración con MongoDB real (testcontainers), explain sin COLLSCAN
```

Dependencias: `mongodb` (driver oficial, async, Tokio) y `bson` con `serde`; `serde`, `thiserror`, `tokio`, `futures`, `tracing`, `time` o `chrono` (una sola), `sha2`, `jsonschema` (spec de escena, en el dominio), `testcontainers` (dev). **El dominio no depende de `bson` ni `mongodb`**: los `*Doc` convierten en el borde (regla hexagonal); así un cambio de BD toca solo este crate. Escribir con `Collection<Doc>` tipadas, nunca `Document` suelto, salvo en pipelines de actualización.

### 13.2 Mapeo puerto -> colecciones

(Los nombres de puertos concretos se fijan en el doc 04; aquí la propuesta mínima. El puerto nuevo respecto al doc 01 es todo lo de cuentas, cola y borrado.)

| Puerto (trait en `ferimenty-aplicacion`) | Colección(es) | Operaciones atómicas clave |
|---|---|---|
| `RepositorioUsuarios` | `usuarios`, `credenciales` (alta) | `crear` (txn), `por_correo`, `por_usuario`, `suspender`, `iniciar_eliminacion`, `reservar_cola` (`$inc` con tope) |
| `RepositorioCredenciales` | `credenciales` | `verificar_y_registrar_fallo`, `cambiar` (txn con sesiones) |
| `RepositorioSesiones` | `sesiones` | `crear`, `rotar` (pipeline atómico, detección de reutilización), `revocar`, `revocar_todas`, `elevar` |
| `RepositorioTokensVerificacion` | `tokens_verificacion` | `emitir` (upsert), `consumir` (`findOneAndDelete`) |
| `RepositorioProyectos` (de `RepositorioDeProyectosPort`, doc 01 §3.1) | `proyectos` | `crear`, `obtener(propietario, id)`, `listar(propietario, keyset)`, `actualizar_con_rev`, `transicionar(estado_desde -> hasta)` (filtro por estado), `a_papelera`, `restaurar` |
| `RepositorioGuiones` | `guiones` | `agregar_version` (tope), `aprobar` (txn con proyecto) |
| `RepositorioEscenas` | `escenas`, `escena_versiones` | `listar_por_proyecto`, `reemplazar_todas` (txn), `editar_spec_con_rev`, `guardar_version` (+poda), `reordenar` (txn), `marcar_estado` |
| `AlmacenArchivos` (+ `RepositorioAssets`) | `assets` + disco | `registrar` (idempotente por `origen`), `marcar_por_borrar`, `huerfanos`, `uso_por_usuario` |
| `RepositorioVoces` | `voces_referencia`, `assets` | `crear_con_consentimiento` (solo `propia`; tope atómico de 3 propias), `listar` (propias del usuario + `incluida` activas), `registrar_uso`, `borrar_inmediato`, `vencidas` (solo `propia`), `bloquear(caso_id)`, `restablecer`, `huella_bloqueada(sha256)` |
| `ColaDeTrabajos` | `trabajos`, `usuarios`, `proyectos` | `encolar` (txn), `reclamar`, `latir`, `completar`, `fallar`, `cancelar`, `reciclar_vencidos`, `estimar_espera`, `reencolar_muerto` |
| `PublicadorDeEventos` / `LectorDeEventos` | `eventos_progreso`, `proyectos.eventos_seq` | `publicar`, `leer_desde(seq)` |
| `RegistroDeWorkers` | `workers` | `autenticar(token)`, `latido`, `revocar` |
| `RepositorioAnuncios` | `anuncios`, `anuncios_descartes` | `vigentes(usuario, ahora)`, `crear`, `descartar` |
| `RegistroDeAuditoria` | `auditoria_admin` | `anotar` (encadena hash; reintento ante colisión), `verificar_cadena` |
| `ContadorDeCuotas` | `uso_eventos`, `cuotas_uso`, `ajustes` | `registrar_consumo` (idempotente por `trabajo_id`), `creditos_ultimas_24h`, `politica` |
| `PlanificadorDeBorrado` | `borrados` + todas las de datos | `programar`, `cancelar`, `ejecutar_paso`, `reaplicar_lapidas` |
| `RepositorioAjustes` | `ajustes` | `leer`, `cambiar` (auditado), `adquirir_liderazgo` |
| `RepositorioDocumentosLegales` | `documentos_legales`, `cambios_documentos` | `vigentes(idioma, ahora)`, `anunciados`, `por_version(codigo, version, idioma)`, `publicar` (recalcula `sha256`), `retirar`, `programar_cambio`, `conteos_cambio` |
| `RepositorioAceptaciones` (solo insertar y leer) | `aceptaciones`, `usuarios` (copia `terminos`) | `registrar_alta(usuario, items)` (en la txn de `RepositorioUsuarios::crear`), `registrar(usuario, items, accion, ctx)` (calcula `seq`, `hash_prev`, `hash`), `historial(usuario)`, `ultima_por_documento(usuario)`, `pendientes(usuario)`, `verificar_cadena(usuario)`, `exportar(usuario)`, `marcar_cuenta_cerrada(usuario)`; y, con rol aparte, `purgar_vencidas()` |
| `RepositorioReportes` | `reportes` (+ lectura de `voces_referencia`/`assets` para el hash) | `crear`, `bandeja(prioridad)`, `cambiar_estado` (filtro por estado), `vaciar_contacto_vencido`, `reincidencias(propietario)`, `bloquear_correo` / `correo_bloqueado(hmac)` (`correos_bloqueados`), `bloquear_huella` / `huella_bloqueada` (`huellas_bloqueadas`), `registrar_contranotificacion`, `strikes(propietario)` |

Los puertos de IA del doc 01/03 (`ScriptWriter`, `CodeGenerator`, `SpeechSynthesizer`, `SubtitleAligner`, render) **no** hablan con Mongo: el worker recibe un trabajo por `ColaDeTrabajos` y el `back` persiste el resultado.

Firma orientativa de la cola (el contrato más delicado):

```rust
#[async_trait::async_trait]
pub trait ColaDeTrabajos: Send + Sync {
    async fn encolar(&self, nuevo: NuevoTrabajo) -> Result<TrabajoId, ErrorCola>; // EtapaYaEnCurso, TopeDeCola
    async fn reclamar(&self, w: &WorkerId, capacidades: &[Capacidad], lease: Duration)
        -> Result<Option<TrabajoReclamado>, ErrorCola>;
    async fn latir(&self, l: &Lease, progreso: Progreso) -> Result<EstadoLatido, ErrorCola>; // LeaseVencido | cancelar
    async fn completar(&self, l: &Lease, resultado: Resultado) -> Result<(), ErrorCola>;
    async fn fallar(&self, l: &Lease, error: ErrorTrabajo) -> Result<(), ErrorCola>;
    async fn cancelar(&self, id: TrabajoId, quien: Actor) -> Result<(), ErrorCola>;
    async fn reciclar_vencidos(&self, ahora: Instante) -> Result<u64, ErrorCola>;
}
```

### 13.3 Errores

`E11000` -> `Duplicado { campo }` (correo, usuario, `clave_activa`); `WriteConflict`/transitorios -> reintento interno acotado (3); validación de documento (`121`) -> `ErrorInterno` (un bug: el dominio debería haberlo impedido) con log sin contenido del documento; `None` de `findOneAndUpdate` condicionado -> error semántico del puerto (`LeaseVencido`, `TransicionInvalida`, `Conflicto{rev}`).

---

## 14. Riesgos y decisiones abiertas

1. **Replica set de un nodo**: añade un poco de RAM/disco por oplog (acotar `oplogSizeMB` a ~256-512 MB [E]). Sin él no hay transacciones; confirmar en el benchmark de arranque (doc 08).
2. **Assets sin respaldo**: si el volumen se pierde, hay que regenerar PNG/audio desde BD (coste de cómputo y la voz sintetizada puede no ser idéntica). Decidir si se respaldan al menos los videos finales vigentes.
3. **Cola justa**: el cálculo de `puntaje` (WFQ simplificado y envejecimiento) se define en el doc 04; si resulta caro, el reclamo puede hacerse por capacidad con orden por `(prioridad, encolado_en)`.
4. **Guion, spec y HTML dentro de BD**: el tamaño por escena es pequeño (< 50 KB con versiones), pero con 10 versiones x 30 escenas x 20 KB de HTML son ~6 MB por proyecto [E]; comprobar crecimiento y, si pesa, mover `escena_versiones.html` antiguo a un asset comprimido.
5. **Voz**: confirmar con la licencia de los pesos del TTS (pendiente en el README) si el embedding derivado cuenta como dato biométrico y fijar con asesoría legal el texto de consentimiento (`texto_version`). El consentimiento **no guarda IP** (marca de tiempo + versión + hash de la muestra); si el abogado exige lo contrario, ver la nota de §3.10.
6. **Plazos de retención** (videos 21 días, voces 180, proyectos 18 meses) son propuestas; deben aparecer en términos y política de privacidad.
7. **Estados del proyecto**: el orden `voz_lista` antes de `escenas_planificadas` sigue el doc 02; cerrar en el doc 04.
8. **Correo normalizado**: no se elimina `+tag` ni puntos; permite registrar varias cuentas con alias del mismo buzón (se mitiga con verificación de correo y límites por registro en el proxy).
9. **Cifrado de campo**: la edición Community no incluye cifrado en reposo del motor; se cubre con LUKS y backups cifrados. El secreto TOTP (admin) se cifra en la aplicación.
10. **Lectura multi-instancia**: con un solo `back` el líder del planificador es trivial; con varias instancias depende del lease de `ajustes/lider_planificador`.
11. **Reportes y casos de menores**: plazos de retención de `reportes` y conservación de pruebas por ley (p. ej. contenido sexual con menores) y datos de un aviso DMCA dependen del abogado y de la jurisdicción (§3.19).
12. **Aceptaciones**: la retención tras el cierre (5 años) es una propuesta [J]; sin IP la prueba es más débil (nota en §3.21); decidir si se guarda `correo_hmac` y si se activa la firma y el ancla diaria (06 ACE-03). El front debe enviar el `sha256` que recibió; si el catálogo y el cliente discrepan, se rechaza (409).

## 15. Resumen

- 27 colecciones (las 22 siguientes más `documentos_legales`, `aceptaciones`, `cambios_documentos`, `correos_bloqueados` y `huellas_bloqueadas`, §3.20-3.24): cuentas (`usuarios`, `credenciales`, `sesiones`, `tokens_verificacion`), contenido (`proyectos`, `guiones`, `escenas`, `escena_versiones`, `assets`, `voces_referencia`), operación (`trabajos`, `eventos_progreso`, `workers`, `ajustes`, `migraciones`) y gobierno (`anuncios`, `anuncios_descartes`, `auditoria_admin`, `uso_eventos`, `cuotas_uso`, `borrados`, `reportes`).
- Datos personales: solo correo y usuario en `usuarios` (más el booleano `terminos.mayoria_declarada`, sin fecha de nacimiento; la evidencia de aceptación vive en `aceptaciones`, append-only, sin IP); hash en `credenciales` aparte; sin IP (tampoco en el consentimiento de voz); la voz propia es el único dato sensible, con consentimiento, retención de 180 días y borrado total (cifrado por archivo); las 2 voces incluidas no son datos personales.
- Archivos en disco/volumen tras el puerto `AlmacenArchivos` (no GridFS); Mongo guarda referencias con escritura atómica `tmp` -> `rename` -> documento y recolector de huérfanos.
- Cola con leases por `findOneAndUpdate` con pipeline, fencing por `token` + `epoca`, reaper, backoff, `muerto` y exclusión "una etapa por proyecto" con índice único parcial sobre `clave_activa`.
- Replica set de un nodo para transacciones cortas (registro, encolado, aprobar guion, cobro); el resto, operaciones de un documento y `rev` optimista.
- Validación `$jsonSchema` estricta (con `additionalProperties: false` en datos personales) más validación profunda de la spec en Rust.
- TTL solo en documentos sin efectos laterales; recolector para assets, voces y proyectos; borrado de cuenta como saga con gracia de 7 días y lápidas que se reaplican tras restaurar backups (<= 35 días).
- Backups nocturnos `mongodump --oplog` cifrados, prueba mensual; migraciones idempotentes con bloqueo, expandir/contraer y sin "down".
- Crate `ferimenty-adaptador-mongodb` (el dominio no conoce `bson`), con un repositorio por puerto y pruebas de `explain` y migraciones con MongoDB real.
- Pendientes: algoritmo de `puntaje`, texto de consentimiento y retenciones finales, respaldo de videos finales (doc 04 y 06).
