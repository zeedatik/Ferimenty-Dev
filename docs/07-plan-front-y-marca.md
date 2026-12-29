# 07 - Plan del front y de la marca (Ferimenty con identidad Zeedatik)

En la ficha del proyecto, **Actualizar** vuelve a abrir la misma dirección y conserva el identificador. Funciona aunque no llegue el módulo del pipeline. El módulo de idioma espera hasta 2,5 s. Las lecturas de proyecto, estado, renders y progreso esperan hasta 8 s. La primera carga reintenta una vez ante caída de red o error del servidor. Al volver a la ficha se consulta el estado y, si hay control externo o imágenes listas, se compara la versión cada cinco segundos. El salto a Resultado conserva el foco accesible sin enmarcar el título.

> Alcance: solo documentación; no se construye nada. Fuentes: `01-analisis-storyforge.md` (§4, pantallas del front original y máquina de estados), `03-vps-modelos-y-capacidad.md` (cola, voz de referencia), kit `_referencia/marca/Zeedatik-kit-de-marca` (`LEEME-PARA-LA-IA.md`, `documentos/*.md`, `css/tokens.css`) y la skill de calidad de sitios web (secciones 1-8). El doc 04 (arquitectura/API) y el 06 (seguridad) ya existen: las rutas de autenticación de este documento usan los nombres de 04 §6.2 y 06 AUT-09/ADM-*; el resto de endpoints marcados "propuesto" aún deben mapearse a 04 §6.2. Los textos legales vienen de `docs/legal/` y las reglas de edad, moderación y contenido sintético de 06 §4.19 (EDAD-01/02/04, MOD-01..07, SIN-01/02), el registro de aceptaciones de 06 §4.20 (ACE-01..09) y 09 (§5-§6, §8-§10, §14); las voces incluidas, de doc 12; los procedimientos de menores y denuncias, de doc 13.
>
> Decisiones vigentes: (a) **todos los usuarios, admin incluido, entran con contraseña (Argon2id) + un código de un solo uso enviado a su correo** (A2F), con exactamente el mismo formulario y flujo; el registro pide correo, nombre de usuario y contraseña (06 AUT-01, AUT-09, ADM-*); (b) la sesión es una cookie de servidor, emitida solo tras el segundo paso; (c) el rol `admin` vive en la sesión del servidor y lo valida siempre el backend; el factor extra del admin, si se adopta, es invisible en la UI (06 ADM-05); (d) toda la comunicación usa HTTPS (HSTS, `upgrade-insecure-requests`).

---

## 1. Marca: cómo conviven Ferimenty y Zeedatik

**Regla:** el producto es **Ferimenty**; la identidad visual es **Zeedatik**. Ferimenty es un producto de Zeedatik, igual que NextHelp, y se presenta así.

| Elemento | Decisión |
|---|---|
| Nombre en la UI, `<title>`, textos | "Ferimenty" (F mayúscula, resto minúsculas). |
| Cabecera de la web | Se usa un **lockup tipográfico**: la palabra "Ferimenty" en Inter 600 con el tracking de `--tracking-heading`, sin símbolo propio. Es texto, no un logo inventado. |
| Pie de página y legales | "Ferimenty es un producto de Zeedatik" con el **logo Zeedatik existente** (`logos/Zeedatik-logo-claro.svg`; en el campo oscuro, `Zeedatik-logo-oscuro.svg`). Derechos: "© 2026 Zeedatik. Todos los derechos reservados." Sin nombre personal, sin ™/®. |
| Favicon / apple-touch / OG | **No existen** los de Ferimenty (ver PENDIENTE-LOGO). Provisional: usar los de Zeedatik (`favicons-og/`) en todo el sitio y marcarlo como pendiente. |
| Correo público | Genérico de Zeedatik (`contacto@zeedatik.com`), nunca uno personal. |
| Contenido | Reglas de `PRODUCT.md`: sin clientes, cifras, precios, testimonios ni años de experiencia inventados; sin "soluciones innovadoras", "transformación digital", "sinergia", "al siguiente nivel"; sin promesas absolutas de privacidad ("sin límite" solo como "de momento", con cuotas blandas y cola justa, según 03). |

> **PENDIENTE-LOGO (abierto, sin responsable ni fecha).** **No hay logos de Ferimenty: nadie los ha creado.** El kit de marca (`_referencia/marca/Zeedatik-kit-de-marca`) solo trae los logos, favicons y OG de **Zeedatik**; no contiene nada de Ferimenty y no se debe inventar ni derivar un símbolo a partir de los de Zeedatik. Mientras no se encargue y se entregue (diseñador o el propio dueño), se usa el lockup tipográfico en la cabecera y los favicons/OG de Zeedatik como provisionales, y el punto queda visible en el checklist de §11 y en las decisiones abiertas de §12.

**Qué falta (a pedir al dueño; no se inventa nada):**
1. **PENDIENTE-LOGO**: un **logo o símbolo de Ferimenty** que hoy no existe (horizontal e icono, claro y oscuro, SVG + PNG). Hasta entonces, el lockup tipográfico.
2. **Favicon, apple-touch-icon (180), icon-512 y og-image 1200x630** específicos de Ferimenty (dependen del logo de PENDIENTE-LOGO; tampoco existen).
3. **Capturas reales de la app** y un video de ejemplo para la landing (hoy no hay evidencia; ver "Landing", estado "marcador de captura pendiente" visible solo en desarrollo, nunca publicado).
4. Textos legales (aviso de privacidad, términos, consentimiento de voz) redactados y **revisados por un abogado**.
5. Decisión de si un color de **error/éxito** funcional rompe la regla "sin color de acento" (ver §3.3; por defecto no se agrega).

---

## 2. Mapa de sitio

Dos zonas con reglas distintas:

- **Pública** (indexable, bilingüe, generada estática): `/`, `/en/`, las páginas legales (`/legal/terminos`, `/legal/contrato`, `/legal/privacidad`, `/legal/cookies`, `/legal/uso-aceptable`, `/legal/voz-clonada`, `/legal/moderacion`; §4.16), `/contacto`, `/404`. `/reportar` es pública y sin cuenta, pero con `noindex`.
- **Aplicación** (privada, `noindex`, requiere sesión salvo registro/login): bajo `/app/`.

```mermaid
flowchart TD
  L["/ Landing (ES) · /en/"] --> R["/registro (correo, usuario, contraseña)"]
  L --> LG["/entrar (login único: correo + contraseña)"]
  L --> LEG["Legales: /legal/terminos /legal/contrato /legal/privacidad /legal/cookies /legal/uso-aceptable /legal/voz-clonada /legal/moderacion"]
  L --> RP["/reportar (sin cuenta)"]
  LEG --> CH["/legal/cambios/:id (cada cambio)"]
  R -. "enlaza" .-> LEG
  LEG --> RP
  R --> V["/verificar (código por correo)"]
  LG --> V
  LG --> RC["/recuperar y /restablecer"]
  V --> P["/app/proyectos"]
  P --> N["/app/proyectos/nuevo"]
  P --> E["/app/proyectos/:id (estado del pipeline)"]
  N --> E
  E --> G["#guion (revisión y aprobación)"]
  E --> ED["/app/proyectos/:id/editor (escenas)"]
  E --> D["#descargas (video y PNG)"]
  P --> VZ["/app/voz"]
  VZ -. "enlaza" .-> LEG
  E -. "Reportar abuso" .-> RP
  P --> CU["/app/cuenta (datos y borrado)"]
  P --> AN["/app/anuncios"]
  P -. "cambio anunciado o restringido" .-> RA["/app/legal/aceptar (reaceptación)"]
  P -. "solo rol admin" .-> AD["/app/admin"]
```

| Ruta | Pantalla | Acceso | Indexable |
|---|---|---|---|
| `/`, `/en/` | Landing | pública | sí |
| `/legal/terminos`, `/legal/contrato`, `/legal/privacidad`, `/legal/cookies`, `/legal/uso-aceptable`, `/legal/voz-clonada`, `/legal/moderacion`, `/contacto` (+ `/en/...`) | Legales (contenido de `docs/legal/`) y contacto | pública | sí |
| `/legal/<ruta>/<version>`, `/legal/cambios/:cambio_id` | Versión histórica de un documento y página de cada cambio anunciado (§4.16) | pública | no (`noindex`) |
| `/reportar` | Canal de denuncias (contenido, derechos de autor/DMCA, abuso de voz, menores) | pública (sin cuenta) | no |
| `/registro` | Registro (correo + usuario + contraseña) | pública | no |
| `/entrar` | Login único, paso 1: correo y contraseña (para todos los roles) | pública | no |
| `/verificar` | Paso 2 del login (código enviado al correo) y confirmación del correo al registrarse | pública con `desafio_id` o token | no |
| `/recuperar`, `/restablecer` | Olvidé mi contraseña: pedir enlace y fijar contraseña nueva (token en el fragmento) | pública | no |
| `/app/proyectos` | Lista de proyectos | sesión | no |
| `/app/proyectos/nuevo` | Creación de proyecto | sesión | no |
| `/app/proyectos/:id` | Estado del pipeline + guion + descargas | sesión (dueño) | no |
| `/app/proyectos/:id/editor` | Editor de escenas | sesión (dueño) | no |
| `/app/voz` | Voces: 2 incluidas (muestra de 10 s) y hasta 3 propias | sesión | no |
| `/app/legal/aceptar` | Reaceptación por clic de cambios y modo restringido (§4.17) | sesión | no |
| `/app/cuenta` | Cuenta y borrado de datos | sesión | no |
| `/app/anuncios` | Anuncios | sesión | no |
| `/app/admin` | Panel admin | sesión con rol `admin` | no |

Navegación: un único menú. "Admin" **no existe en el DOM** ni en el JS cargado salvo que `GET /api/me` devuelva `rol: "admin"`; el login no tiene opción de admin. Esto es solo comodidad: la autorización real es del backend (cada endpoint `/api/admin/*` responde el mismo 404 genérico a quien no sea admin, sea anónimo o usuario normal, para no delatar el rol; 06 ADM-07).

---

## 3. Sistema de diseño (derivado de los tokens Zeedatik)

Se reutiliza `css/tokens.css` **sin modificar** (ruta de fuente ajustada a `/assets/fonts/`). Capa propia de Ferimenty en `css/app.css`, que solo define alias de rol y componentes, no colores nuevos.

### 3.1 Principios
- Marfil de fondo, carbón de texto y acción; Inter variable autoalojada; texto >= 15 px (`--text-small` = 15 px es el mínimo); contraste AA.
- Sin color de acento, sin degradados, sin sombras, sin divisores: la jerarquía se hace con espacio, peso tipográfico y el paso `--color-ground-raised` (superficie).
- **Un solo campo oscuro por página** (`--color-field`): en la landing, el bloque del producto; en la app, el **visor** (panel del video o de la escena) o el panel de progreso, nunca ambos a la vez en la misma vista.
- Esquinas rectas (`--radius-control: 0`); `--radius-device` (12 px) solo para el marco del visor de video/imagen.
- Movimiento mínimo: `--duration-press` 140 ms, `--duration-state` 160 ms, `--ease-out`; todo bajo `prefers-reduced-motion: reduce` queda sin transición.

### 3.2 Tokens usados (todos existentes)
Color: `--color-ground`, `--color-ground-raised`, `--color-ink`, `--color-ink-soft`, `--color-action(-hover)`, `--color-on-action`, `--color-field(-deep)`, `--color-on-field(-soft)`, `--color-pending` (solo marcador de desarrollo). Tipografía: `--text-display/h2/h3/body/small`, `--font-mono` (log del pipeline, ids de escena). Espaciado: `--space-1..9`, `--gutter`, `--container`, `--control-height` (48 px). Foco: `--focus-ring` (anillo carbón de 2 px con 2 px de separación; sobre campo oscuro se invierte a `--color-on-field`).

### 3.3 Estados sin color de acento (decisión de diseño)
El estado del pipeline **nunca se comunica solo con color** (accesibilidad y ausencia de acento). Cada estado combina texto + glifo + tratamiento:

| Tipo | Tratamiento |
|---|---|
| Pendiente | glifo círculo vacío, texto `--color-ink-soft` |
| En curso | glifo de progreso (anillo parcial), texto en peso 600, barra con relleno carbón |
| Hecho | glifo marca de verificación, texto regular |
| En cola | glifo reloj + "Posición 3 de 7" |
| Error | glifo "!" dentro de rombo, borde de 2 px carbón, fondo `--color-ground-raised`, mensaje en texto y botón "Reintentar" |
| Cancelado | glifo "-" tachado, texto atenuado |

Los glifos son SVG en línea o en un sprite propio (`/assets/icons/sprite.svg`), con `aria-hidden` y el texto siempre presente. Si el dueño aprueba colores funcionales (rojo/verde apagados) se agregarían como tokens nuevos **solo para error y éxito** y siempre acompañados del glifo; hasta decidirlo, no existen.

### 3.4 Componentes (inventario)
Botón primario (carbón, 48 px, esquinas rectas), botón secundario (borde carbón de 1.5 px, sin fondo), botón de texto, campo de texto y área de texto (borde carbón, etiqueta visible siempre, ayuda y error asociados con `aria-describedby`), casilla y selector, **pila de etapas** (stepper vertical), **insignia de estado**, panel de progreso con log, tarjeta de versión de guion, tira de miniaturas de escenas, tarjeta de escena, diálogo modal (`<dialog>` nativo), aviso en línea (`role="status"`/`role="alert"`), esqueleto de carga, estado vacío, paginación simple, tabla (admin), selector de idioma.

---

## 4. Pantallas y wireframes

Convención: `[Botón]`, `( ) opción`, `[x] casilla`, `{...}` zona dinámica.

### 4.1 Landing pública (`/`, `/en/`)
Secciones, una por pantalla de scroll, sin cifras ni clientes inventados:
1. **Cabecera**: lockup "Ferimenty" · Cómo funciona · Privacidad · ES|EN · [Entrar] [Crear cuenta].
2. **Héroe**: h1 que explique lo que hace (ej. "Convierte una idea en un video narrado"), subtítulo de una frase, [Crear cuenta], enlace "Cómo funciona".
3. **Cómo funciona** (4 pasos con diagrama SVG simple: idea -> guion que tú apruebas -> escenas y voz -> video + PNG).
4. **Campo oscuro**: el producto (captura real cuando exista; marcador oculto en publicación) y qué recibes (video, PNG sueltos).
5. **Voz y datos**: explica la voz de referencia con consentimiento y que solo se pide correo, nombre de usuario y contraseña (esta se guarda únicamente como hash). Sin promesas absolutas.
6. **Cuotas y cola** (honesto): "uso sin límite de momento, con cola justa". Sin precios.
7. **Pie**: "Ferimenty es un producto de Zeedatik" + logo Zeedatik, términos, contrato, privacidad, cookies, uso aceptable, voz clonada, moderación, "Reportar abuso" y contacto (§4.16).

```
+------------------------------------------------------------------+
| Ferimenty    Cómo funciona  Privacidad        ES|EN [Entrar][Crear]|
|                                                                    |
|  Convierte una idea                                                |
|  en un video narrado                       (diagrama SVG simple)   |
|  Una frase de apoyo concreta.                                      |
|  [Crear cuenta]  Cómo funciona                                     |
|                                                                    |
|  1 Idea   2 Guion aprobado   3 Escenas y voz   4 Video + PNG       |
|                                                                    |
|  ################ campo oscuro (único) ########################    |
|  # captura real de la app (pendiente)   qué recibes: video, PNG #  |
|  ##############################################################    |
|  Ferimenty es un producto de [logo Zeedatik]  Privacidad Términos  |
+------------------------------------------------------------------+
```
SEO: ver §10.

### 4.2 Registro (`/registro`)
Solo **correo**, **nombre de usuario** y **contraseña** (los únicos datos de la cuenta; la contraseña se guarda solo como hash Argon2id), más **dos casillas independientes y sin premarcar**: mayoría de edad (06 EDAD-01, 09 §6.4) y aceptación de los documentos legales con sus enlaces (06 ACE-01). No se pide fecha de nacimiento, edad ni IP. **Los textos y sus versiones no están embebidos en el front**: al cargar la pantalla se piden a `GET /api/v1/legal/documentos?idioma=<es|en>` (público; ACE-04) y de ahí salen los enlaces, la versión mostrada y el `sha256` que se enviará.

```
+--------------------------------------------------------------+
| Crear cuenta                                                  |
| Correo        [__________________]                            |
| Usuario       [__________________]                            |
|   3-24 caracteres: letras, números                            |
| Contraseña    [__________] [Ver]                              |
|   Mínimo 12 caracteres. Sin reglas raras; se rechazan las     |
|   filtradas                                                   |
| [ ] Confirmo que tengo 18 años o más (o la mayoría de edad de |
|     mi país, si es mayor). Ferimenty no está dirigido a       |
|     menores.                                                  |
| [ ] Acepto los Términos y Condiciones, el Contrato de Usuario |
|     y Licencia de Uso, la Política de Uso Aceptable, la       |
|     Política de Contenido y Moderación, la Política de Voz    |
|     Clonada y la Política de Cookies, y he leído la Política  |
|     de Privacidad. (cada nombre es un enlace; versión vigente)|
| [Crear cuenta]                                                |
| ¿Ya tienes cuenta? Entrar                                     |
+--------------------------------------------------------------+
```
- **Casilla de edad (18+)**: texto literal de 09 §6.4 (documento `mayoria_edad` del catálogo), sin marcar por defecto, separada de la de aceptación. Si falta al enviar: error en línea "Ferimenty es solo para personas mayores de edad." (`role="alert"`, foco en la casilla), **no se envía nada** y no se crea ni se guarda nada; el servidor la exige igualmente y responde 400 si `mayoria_declarada` no es `true` (EDAD-01). Para no insistir tras un rechazo se puede recordar solo en `sessionStorage` (con `try/catch`, nunca en el servidor).
- **Casilla de aceptación con enlaces**: una sola casilla, sin premarcar, cuyo texto enlaza (pestaña nueva, `rel="noopener noreferrer"`) a `/legal/terminos`, `/legal/contrato`, `/legal/uso-aceptable`, `/legal/moderacion`, `/legal/voz-clonada`, `/legal/privacidad` y `/legal/cookies` en la **versión vigente** que muestra la pantalla. Error si falta: "Debes aceptar los términos y las políticas para crear la cuenta."
- **Qué envía el front** a `POST /api/v1/auth/register`: `{correo, usuario, contrasena, idioma, mayoria_declarada: true, aceptaciones: [{codigo, version, sha256}]}`. `idioma` es el idioma de la pantalla (`es`|`en`), el mismo en que se mostraron los textos y cuyo `sha256` se acepta. `aceptaciones` lleva **los 8 documentos del alta** (`mayoria_edad`, `terminos`, `contrato_licencia`, `uso_aceptable`, `contenido_moderacion`, `privacidad`, `politica_voz`, `cookies`), con la `version` y el `sha256` **tal como los devolvió el catálogo** al cargar la pantalla (el front no los calcula ni los reescribe; 06 ACE-01, ACE-04).
- **409 `LEGAL_VERSION_STALE`**: el cuerpo trae los documentos vigentes. El front **no crea nada** (el servidor tampoco), recarga el catálogo, **desmarca la casilla de aceptación**, conserva los demás campos (nunca la contraseña en `sessionStorage`), resalta los documentos que cambiaron y muestra "Actualizamos nuestros textos mientras llenabas el formulario. Revísalos y vuelve a aceptar." (`role="alert"`). No reintenta solo: hace falta un clic nuevo del usuario.
- Contraseña: `type="password"`, `autocomplete="new-password"`, permitir pegar y gestores de contraseñas, botón "Ver", límite superior alto (>= 128), sin reglas de composición (06 AUT-02). Al enviar: respuesta **idéntica** exista o no el correo ("Si el correo es válido, te enviamos un mensaje para confirmarlo") para no revelar cuentas (también si el correo está en la lista de bloqueo de EDAD-04: el front no puede saberlo y no lo muestra); la confirmación del correo llega con un código o enlace (ver 4.4). Errores en línea: formato de correo, usuario inválido o tomado (aquí sí se informa; alternativa a decidir en 06), contraseña débil o filtrada, casilla de edad o de aceptación sin marcar, limitación de intentos (429 con texto "Espera un minuto").

### 4.3 Login único, paso 1 (`/entrar`)
Un único formulario para todos los roles, con contraseña. **No hay selector, enlace ni variante de admin.** El rol lo resuelve el servidor tras autenticar y el front nunca lo adivina.

```
+------------------------------------+
| Entrar                             |
| Correo      [____________________] |
| Contraseña  [__________] [Ver]     |
| [Continuar]                        |
| ¿Olvidaste la contraseña? Recuperar|
| ¿No tienes cuenta? Crear cuenta    |
+------------------------------------+
```
`POST /api/v1/auth/login {correo, contrasena}` devuelve **siempre** el mismo cuerpo con un `desafio_id` (también con correo inexistente o contraseña errónea) y el front pasa al paso 2; el único error visible en este paso es el genérico de límite de intentos. `autocomplete="username"` / `"current-password"`. Foco al mensaje de estado (`role="status"`).

### 4.4 Código de verificación, paso 2 (`/verificar`)
Dos usos con la **misma pantalla**: completar el login (A2F) y confirmar el correo al registrarse. En el login, el código de un solo uso llega al correo del usuario (8 dígitos, caduca a los 10 min, máx. 5 intentos; 06 AUT-09); no hay "recordar este dispositivo". El `desafio_id` se guarda solo en memoria del front (no en `localStorage`).

```
+------------------------------------+
| Revisa tu correo                   |
| Enviamos un código a a***@x.com    |
| Código de verificación             |
| [ ____________ ]                   |
| [Verificar]   [Reenviar (en 60 s)] |
| Volver                             |
+------------------------------------+
```
Reglas: **mismo formulario, misma etiqueta y mismo campo para todos los usuarios, admin incluido** (campo `inputmode="numeric"`, `autocomplete="one-time-code"`, `maxlength` amplio sin indicar la longitud esperada); el front no explica ni anuncia ningún factor extra: si la cuenta lo exige (06 ADM-05), se escribe en ese mismo campo y la UI no cambia. Errores genéricos ("Código no válido o caducado") con el mismo texto para cualquier causa; tras agotar intentos, "Vuelve a empezar" lleva a `/entrar`. En la confirmación de correo del registro puede venir también un enlace con token en el **fragmento** (`#t=...`): el JS lo lee, hace `POST /api/v1/auth/verify-email`, **borra el fragmento con `history.replaceState`** y continúa. Tras verificar el login, `POST /api/v1/auth/login/verify` emite la sesión y redirige a `/app/proyectos`.

Estados: {Enviando...} -> {Listo, entrando} | {Código no válido o caducado: [Reenviar] [Volver]} | {Demasiados intentos: espera}.

### 4.5 Lista de proyectos (`/app/proyectos`)
Mejora respecto del original: muestra el estado en texto+glifo, la **posición en cola** si aplica y se reanuda sola (SSE) si hay trabajo en curso.

```
+------------------------------------------------------------------+
| Ferimenty  Proyectos  Voz  Anuncios (2)        usuario ▾  ES|EN  |
|------------------------------------------------------------------|
| Tus proyectos                               [Nuevo proyecto]      |
|                                                                    |
| Nombre              Estado                     Actualizado         |
| La casa del lago    ✓ Video listo              hace 2 h   [Abrir]  |
| Cuento del zorro    ◔ Generando escenas 4/12   hace 1 min [Abrir]  |
| Receta de pan       ⏱ En cola · posición 3     hace 5 min [Abrir]  |
| Aviso legal         ! Error en audio           ayer       [Abrir]  |
+------------------------------------------------------------------+
```
Acciones por fila: Abrir, Borrar (diálogo de confirmación; 409 si hay etapa corriendo: "Cancela primero la ejecución").

### 4.6 Creación de proyecto (`/app/proyectos/nuevo`)
Basada en `CrearProyectoRequest` del original, simplificada: sin selector de motor (SDXL/Flux ya no existe: las imágenes se generan por código y captura, doc 02); el "preset de estilo" pasa a ser **dirección de arte** para el LLM.

```
+------------------------------------------------------------+
| Nuevo proyecto                                             |
| Nombre        [____________________________]              |
| Tu idea       [____________________________]              |
|               [____________________________]  (0/2000)     |
| Duración      [ 2 ] min [ 0 ] s     Escenas aprox. [ 20 ]  |
| Estilo        ( ) Stickman ( ) Realista ( ) Anime ...      |
| Tono          [x] Humor  [ ] Épico ...   (con descripción)  |
| Restricciones [ ] catálogo ...  Texto libre [__________]   |
| Voz           ( ) Predeterminada  ( ) Mi voz de referencia |
| [ ] Subtítulos        Partes del video [ 1 ]               |
| Avanzado ▸  umbral del crítico, máx. reescrituras          |
| [Crear y generar guion]    [Cancelar]                      |
+------------------------------------------------------------+
```
Validación en cliente (longitudes, rangos) **y** en servidor; el servidor manda. Aviso de capacidad: "Hay N proyectos delante; tu trabajo entrará en cola".

### 4.7 Estado del pipeline en tiempo real (`/app/proyectos/:id`)
Pila de etapas con la máquina de estados del 04 §3.2 (`BORRADOR -> GUION_GENERADO -> GUION_APROBADO -> PRODUCCION -> LISTO_PARA_ENSAMBLAR -> ENSAMBLADO`) y estados adicionales de cola. En `PRODUCCION` hay **dos pistas independientes que avanzan a la vez**, **Voz** y **Escenas** (su orden es irrelevante: la voz narra lo que se ve y los momentos clave fragmentan todo el guion); solo **Ensamblado** espera a ambas. La UI las muestra en paralelo, no como pasos consecutivos. Información por **SSE** (§6), con respaldo de sondeo.

Estados de ejecución por trabajo: `en_cola` (con `posicion` y `espera_estimada_s`), `ejecutando` (con `etapa`, `paso_actual/paso_total`, `porcentaje`), `completado`, `error` (con `codigo` y mensaje legible), `cancelado`.

```
+------------------------------------------------------------------+
| La casa del lago        [Correr todo automático] [Cancelar] [···] |
| Conexión en vivo: ● conectada                                     |
|------------------------------------------------------------------|
| ✓ 1 Guion          v3 aprobada (score 8.4)            [Revisar]   |
| En paralelo (el orden no importa):                                |
| ◔ 2a Voz           párrafo 7 de 18 ......... 38%                  |
| ◔ 2b Escenas       18 momentos clave · 5 de 18 listas             |
| ○ 3 Ensamblado     espera a la voz y a las escenas                |
|                                                                    |
| Cola: tu trabajo está en la posición 2 · espera aprox. 6 min      |
| ############ campo oscuro: registro (monoespaciado) ###########   |
| # [guion] versión 3 aprobada                                   #  |
| # [voz] párrafo 7/18 sintetizado                               #  |
| ###############################################################  |
|                                                                    |
| Resultado:  (visor de video)   [Descargar video] [Descargar PNG]  |
+------------------------------------------------------------------+
```
Reglas: un botón por etapa (o por pista), habilitado según el estado que reporta el servidor (el front **no duplica** `ORDEN_ESTADOS`: usa `acciones_permitidas` del DTO, propuesto, para evitar el defecto del original); botones deshabilitados mientras hay trabajo activo; al recargar con trabajo en curso se **re-adjunta** el SSE automáticamente (defecto del original corregido). El registro es un `role="log"` con `aria-live="off"`; los cambios de estado relevantes se anuncian en una región `role="status"` aparte, para no saturar al lector de pantalla.

### 4.8 Revisión y aprobación de guion (sección de la misma pantalla)
Carrusel de versiones con puntuación y comentarios del crítico, insignias "mejor puntuación" y "aprobada", aviso si score < umbral.

```
+------------------------------------------------------------------+
| Guion   ◀ Versión 3 de 4 ▶    Puntuación 8.4 / 10   [Mejor]       |
|------------------------------------------------------------------|
| (texto del guion, solo lectura, 66ch, texto plano)                |
|                                                                    |
| Comentarios del crítico:                                          |
|  - ritmo adecuado ...   - el final es abrupto ...                 |
| ⚠ Esta versión está por debajo del umbral (8.0).                 |
| [Aprobar esta versión]   [Pedir otra reescritura]                 |
+------------------------------------------------------------------+
```
"Aprobar" abre un `<dialog>` de confirmación si está bajo el umbral. El texto se inserta con `textContent`/`white-space: pre-wrap`, nunca como HTML.

### 4.9 Editor integrado de escenas (`/app/proyectos/:id/editor`)
Corrige límites del original: sin `prompt()` ni `confirm()` nativos, con teclado, con reordenar accesible y regeneración **por escena y por imagen** con estado de cola propio. "Escena" = nodo; cada una tiene narración (texto) y su imagen PNG (código HTML/CSS/SVG capturado, doc 02).

```
+------------------------------------------------------------------+
| ← Proyecto   Editor de escenas          [Volver a ensamblar video]|
|------------------------------------------------------------------|
| [1][2][3][4◀][5][6] ... (miniaturas, tira desplazable)            |
|------------------------------------------------------------------|
| Escena 4 · 4,2 s            [← Mover] [Mover →] [Borrar]          |
| +----------------------+  Narración                               |
| |   (imagen PNG)       |  [______________________________]       |
| |                      |  [______________________________]       |
| +----------------------+  Indicación de la imagen (prompt)        |
| [Regenerar imagen]        [______________________________]       |
| ▶ voz del párrafo ──○── 0:02 [Regenerar voz del párrafo]                       |
| [Guardar cambios]   [+ Agregar escena después de esta]            |
| Estado: ⏱ regenerando imagen · posición 1 (prioridad alta)       |
+------------------------------------------------------------------+
```
La regeneración manual de una escena entra en la cola con prioridad alta (P1, antes de "regenerar todo"; 03 §7.1), por eso la posición suele ser baja. La voz es de todo el guion y no depende de las escenas: regenerar la voz de un párrafo no toca las imágenes, y regenerar una imagen no toca la voz; los dos cambios solo se reúnen al volver a ensamblar. Reglas: guardar con `PATCH` y control de versión optimista (`If-Match`/`revision`, propuesto) para evitar pisar cambios; mientras una escena regenera, sus controles quedan deshabilitados y el resto sigue editable; al terminar se actualiza **solo esa miniatura** (cache-busting con la `revision`, no con `Date.now()` global); reordenar con botones y arrastrar, ambos con alternativa de teclado y anuncio `aria-live`; borrar y "agregar escena" usan `<dialog>`. Tras editar, el botón "Volver a ensamblar" crea una nueva versión `video_vN` (no pisa las anteriores).

### 4.10 Descarga de video y PNG sueltos
Dentro de la vista del proyecto y del editor.

```
+------------------------------------------------------------------+
| Resultado                                                         |
| Video v3  (visor)  [Generado con IA]  [Descargar MP4 · 24 MB]     |
|   [Reportar abuso]                          Versiones: v1 v2 v3   |
| Imágenes (PNG):   [Descargar todas (.zip)]                        |
|  [1.png] [2.png] [3.png] ...  (cada miniatura: [Descargar])       |
+------------------------------------------------------------------+
```
Descargas con `<a download>` hacia endpoints autenticados con `Content-Disposition: attachment`. Se muestra el peso. Si el video se generó en N partes, listar cada parte.

**Rótulo "Generado con IA" (06 SIN-01, SIN-02; 09 §8.3).** Es una etiqueta visible y no descartable (texto, no solo icono; contraste AA) junto al reproductor, en cada fila de descarga (video, audio exportado y PNG con voz o video asociados) y en el menú de compartir o copiar enlace, si existe. Debajo del reproductor: "Este video usa voz sintética y está marcado como generado con IA. No lo presentes como una grabación real." El rótulo permanente en la imagen del propio MP4 lo pone el ensamblador (no el front), por lo que el visor no ofrece ninguna opción para ocultarlo. Cerca del botón de descarga se avisa: "Los archivos incluyen metadatos legibles por máquina (`ai_generated=true`, generador, versión del modelo y fecha), sin datos personales; quitarlos incumple los términos." El enlace "Reportar abuso" abre `/reportar` con el objetivo precargado (§4.15). El front no calcula ni escribe estas marcas; solo las muestra.

### 4.11 Gestión de voz de referencia (`/app/voz`)
Dos tipos de voz en la misma pantalla (doc 12 §3.3, §5; 05 §3.10): las **2 voces incluidas** gratuitas (`tipo: incluida`) y las **propias** (`tipo: propia`), con **hasta 3 voces propias por cuenta** (las incluidas no cuentan; política de voz §4, 06 VOZ-08). La pantalla se alimenta de un solo `GET /api/v1/voices`, que devuelve incluidas activas y propias con `tipo`, `estado` y, si está bloqueada, `caso_id`.

**Selector de voces incluidas.** Arriba, dos tarjetas destacadas, "Voz Ferimenty 1 (femenina)" y "Voz Ferimenty 2 (masculina)": nombre, género, idioma, etiqueta "Voz sintética incluida", **botón "Escuchar muestra (10 s)"** (`<audio>` de la muestra estática `asset_muestra_ui`, precargada bajo demanda, con `aria-label`, operable con teclado y la **transcripción de la frase** visible), enlace "Licencia y créditos" (la atribución de `atribucion_texto`, doc 12 §4) y botón "Usar esta voz". Sin consentimiento, sin atestación y sin caducidad. La femenina (o la que gane la prueba A/B de doc 12 §6, `ajustes.voz_por_defecto_id`) viene **preseleccionada** para que un usuario nuevo genere su primer video sin subir nada; si ya tiene voz propia, se preselecciona la última usada. Si solo hay una incluida activa (doc 12 §8), solo se muestra una tarjeta.

```
+------------------------------------------------------------------+
| Voces incluidas (gratis)                                           |
| ( Voz Ferimenty 1 · femenina · es )  [▶ Escuchar 10 s] [Usar]    |
|   Voz sintética incluida · Licencia y créditos                    |
| ( Voz Ferimenty 2 · masculina · es ) [▶ Escuchar 10 s] [Usar]    |
|                                                                    |
| Tus voces propias (2 de 3)                                         |
| · Mi voz     ✓ lista (12 oct)    [Escuchar] [Eliminar] [Reportar] |
| · Narrador   ⛔ Bloqueada por una denuncia (caso 66f6…)           |
|              [Ver el caso y presentar contranotificación]         |
|                                                                    |
| Subir muestra:  [ Elegir archivo ] WAV/MP3, 20-30 s, ≤ 10 MB      |
| Aviso: No subas voces de otras personas sin su permiso ni de      |
| personas públicas. Si lo haces, podemos bloquear la voz y tu      |
| cuenta. (Política de voz)                                          |
| ┌ Declaración (v. voz-atestacion-2026-11-r1, texto completo) ───┐ |
| │ Declaro, bajo mi responsabilidad, que: 1. La voz es mía o su   │ |
| │ titular, mayor de edad, me dio autorización expresa ... 2. No es│ |
| │ de un menor, fallecido sin autorización, figura pública ni de  │ |
| │ otra persona sin permiso. 3. La usaré solo en mis videos ...   │ |
| │ 4. Entiendo que Ferimenty bloqueará la voz si hay una denuncia │ |
| └──────────────────────────────────────────────────────────────┘ |
| [ ] Acepto esta declaración para ESTA muestra                     |
| [Subir y preparar voz]       ¿Abuso con una voz? Reportar abuso   |
+------------------------------------------------------------------+
```
- **Atestación completa en CADA subida** (06 VOZ-01, VOZ-11; política de voz §3): el texto íntegro (es/en según el idioma de la interfaz, tomado de `GET /api/v1/legal/documentos/atestacion_voz/{version}`) se muestra **dentro de la pantalla, no detrás de un enlace**, junto a una casilla sin premarcar y **que se desmarca tras cada subida** (no se reutiliza la de una subida anterior, ni se recuerda en el navegador). El front envía `POST /api/v1/voices` (multipart: muestra + `atestacion {texto_version, sha256, idioma, aceptada: true, declaraciones[5]}`) con el `sha256` recibido del catálogo; si el texto cambió mientras tanto, `409 LEGAL_VERSION_STALE`: se recarga el texto, se desmarca la casilla y se pide aceptar de nuevo. **Qué se registra: fecha y hora UTC, versión y hash SHA-256 del texto, idioma, declaraciones, la cuenta y el hash de la muestra. No se registra ni se muestra la IP** (05 §3.10, 06 VOZ-01); la pantalla no la menciona.
- **Aviso fijo junto al botón de subir** (06 VOZ-12): "No subas voces de otras personas sin su permiso ni de personas públicas. Si lo haces, podemos bloquear la voz y tu cuenta." con enlace a `/legal/voz-clonada`.
- **Tope de 3 voces propias**: al alcanzarlo, "Subir" se desactiva con "Has llegado al máximo de 3 voces propias; elimina una para subir otra" (las incluidas no cuentan; el servidor responde `409 VOICE_LIMIT` si se intenta igualmente, **sin consumir la atestación**). Otros errores de subida: `409 VOICE_SAMPLE_BLOCKED` ("Esta muestra no se puede usar"; sin revelar el caso), `413`/`415`/`422` (tamaño, formato, duración).
- **Botón "Reportar abuso"** en `/app/voz` (por voz propia o incluida) y en el reproductor (§4.10): enlaza a `/reportar?tipo=voz_abuso&objeto=<id>` (§4.15), sin copiar contenido.
- **Estados**: sin voz propia (vacío, con las incluidas disponibles), subiendo (progreso), procesando (en cola, calcula el embedding), lista, tope de 3 alcanzado, error de formato/duración, y **voz `bloqueada` por denuncia** (término único en todos los docs; 05 §3.10, 13 §8.4): la tarjeta muestra "Bloqueada por una denuncia (caso X)", **no permite usarla ni descargarla**, ofrece "Eliminar" y "Presentar contranotificación" (formulario de <= 1500 caracteres: declaración de que la voz es propia o de que hay autorización escrita del titular mayor de edad; **sin adjuntos**; ventana de 10 días corridos visible; `POST /api/v1/voices/{id}/counter-notice`) y aclara que **no restablece nada por sí sola**: decide una persona (política de voz §7, doc 13 §8.5). Un proyecto que usaba esa voz muestra "audio bloqueado por una denuncia (caso X)" (evento SSE `voice.blocked`, §6) y se conserva con su guion y escenas; si se intenta generar con ella, la API responde **`423 VOICE_BLOCKED`** y el front ofrece elegir otra voz. Los videos retenidos (nivel 2 de doc 13 §8.4) aparecen como "Retenido durante la revisión de un caso" y no se pueden ver ni descargar.
- "Eliminar" (solo propias) borra el archivo y el embedding (borrado inmediato, cifrado por archivo); a los 150 días sin uso se avisa por correo y a los 180 se elimina (política de voz §5). Las incluidas no se eliminan ni caducan.
- Con `403 LEGAL_REACCEPT_REQUIRED` el uso de voces queda en modo restringido (§4.17).

### 4.12 Cuenta y borrado de datos (`/app/cuenta`)
```
+------------------------------------------------------------------+
| Cuenta                                                            |
| Usuario: luna_87        Correo: l***@correo.com   [Cambiar correo]|
| Idioma: (•) Español ( ) English                                   |
| Contraseña: [Cambiar contraseña]  (avisamos por correo del cambio) |
| Sesiones:  Este dispositivo   [Cerrar sesión]  [Cerrar en todos]  |
|                                                                    |
| Tus datos                                                         |
|  [Descargar mis datos]  (proyectos, voz, cuenta, legal)           |
|                                                                    |
| Documentos que aceptaste                                          |
|  Términos y Condiciones  v. 2026-11.1  02 nov 2026 10:10 UTC      |
|  Política de Voz         v. voz-2026-11  03 nov 2026 19:00 UTC    |
|  [Ver historial completo]  [Constancia TXT]  [Constancia PDF]     |
|                                                                    |
| Zona de borrado                                                   |
|  Borrar mi cuenta elimina proyectos, videos, imágenes y voz.      |
|  Escribe tu usuario y tu contraseña, y el código del correo:      |
|  [__________] [__________] [______]                               |
|  [Borrar mi cuenta y mis datos]                                   |
+------------------------------------------------------------------+
```
**Historial de aceptaciones y constancia** (06 ACE-05; 04 §6.2 grupo Legal): la lista sale de `GET /api/v1/me/aceptaciones` (paginado, solo del propio usuario): por fila, documento, versión, idioma, acción (`registro`, `reaceptacion`, `voz_subida`, aviso visto...), fecha y hora **UTC**, y el hash (`sha256`) abreviado con "copiar"; cada fila enlaza al texto exacto aceptado (`/legal/<documento>/<version>`). "Constancia" llama a `GET /api/v1/me/aceptaciones/constancia?formato=txt|pdf` (se genera al momento y se descarga con `attachment`; no se guarda); incluye la huella final de la cadena y cómo verificar los hashes. Se explica que **no se guarda IP**. "Descargar mis datos" produce el ZIP de `GET /api/v1/me/exportacion`, que incluye la carpeta `legal/` (`aceptaciones.json`, `constancia.txt` y los textos aceptados). Si hay un cambio anunciado, la pantalla muestra el mismo banner de §4.17 con "Exportar mis datos" y "Cerrar mi cuenta". Las sesiones duran 14 días y se cierran tras 24 h sin uso (06 AUT-03); el texto "Sesiones" lo aclara.

El borrado exige reconfirmación (escribir el usuario + la contraseña + un código nuevo enviado al correo, a definir en 06), se rechaza con 409 si hay trabajo en curso salvo que se cancele, y confirma el plazo real de eliminación (copias de seguridad incluidas) con la cifra que fije el 06; no se promete borrado inmediato si no lo es.

### 4.13 Anuncios (`/app/anuncios`)
Lista de avisos del operador (mantenimientos, cambios de cuota, novedades) y un aviso **bloqueante solo en casos críticos**. Contador de no leídos en el menú.

```
+------------------------------------------------------------------+
| Anuncios                                                          |
| ● Mantenimiento el sábado 03:00-04:00      hace 1 d   [Marcar leído]|
| ○ Nueva opción de subtítulos               hace 6 d               |
+------------------------------------------------------------------+
```
Vacío: "No hay anuncios". Además, un banner discreto (`role="status"`) en la lista de proyectos con el último anuncio no leído. El contenido de anuncios es **texto plano o Markdown de subconjunto seguro** (sin HTML crudo; skill §6-7).

### 4.14 Vista admin (`/app/admin`, solo rol admin)
Se carga por import dinámico únicamente si `/api/me` devuelve `rol: "admin"`. Secciones: Cola y capacidad, Usuarios, Anuncios (alta/edición), Salud de servicios.

```
+------------------------------------------------------------------+
| Admin   [Cola] [Usuarios] [Anuncios] [Salud]                      |
|------------------------------------------------------------------|
| Cola: 7 en espera · 2 ejecutando · espera mediana 5 min           |
| Trabajo   Usuario   Etapa     Estado       Cuándo   Acción        |
| #482      luna_87   audio     ejecutando   2 min    [Cancelar]    |
| #483      pedro     guion     en cola (1)  1 min    [Prioridad]   |
| Usuarios: buscar [____]  cuota, bloquear, ver uso (sin contenido)  |
+------------------------------------------------------------------+
```
Principio de mínimo acceso: el admin ve **uso, no contenido** (no abre guiones ni videos de usuarios salvo política explícita del 06). Toda acción admin queda auditada en el servidor (el front solo envía la intención).

---

### 4.15 Denuncias (`/reportar`)
Canal público, **sin cuenta**, para denunciar contenido, avisos de derechos de autor (DMCA y equivalentes), abuso de voz y menores (06 MOD-01; política de contenido y moderación §4-§7; 05 §3.19 `reportes`). Se llega desde el pie de página (todas las pantallas), el reproductor (§4.10), `/app/voz` y las páginas legales; los enlaces desde un objeto precargan `objeto` y `tipo` (`/reportar?tipo=voz_abuso&objeto=<id>`), nunca el contenido denunciado.

```
+--------------------------------------------------------------+
| Reportar abuso                                                |
| Qué quieres denunciar                                         |
| (o) Contenido (violencia, odio, acoso, suplantación...)       |
| (o) Derechos de autor (aviso DMCA)                            |
| (o) Mi voz usada sin permiso / deepfake                       |
| (o) Un menor de edad usa el servicio o aparece en contenido   |
| Enlace o código del objeto  [______________]  (opcional)      |
| Motivo        [ lista según tipo ▾ ]                          |
| Descripción   [____________________________] (máx. 1000)      |
|   No pegues aquí el contenido denunciado ni datos de terceros.|
| -- Solo derechos de autor (elementos del aviso) --            |
| Obra protegida y dónde está  [______]                         |
| [ ] Declaro de buena fe que el uso no está autorizado y que   |
|     la información es exacta; actúo como titular o su         |
|     representante.   Nombre y firma [______________]          |
| -- Contacto (solo si quieres respuesta) --                    |
| Correo [______________]  Soy: [ titular de la voz ▾ ]         |
| [Enviar denuncia]                                             |
| Respuesta: "Hemos recibido tu denuncia. Caso n.º 66f6...".    |
+--------------------------------------------------------------+
```
- **Tipos y motivos** (códigos de 05 §3.19): `contenido`, `derechos_autor`, `menor` (`usuario_menor_detectado`, `aviso_tutor`, `contenido_sexual_menores`; los códigos `declaracion_propia`, `hallazgo_admin` y `aviso_soporte` son internos y no salen en el formulario) y `voz_abuso` (`voz_sin_autorizacion`, `suplantacion`, `titular_revoca`). El campo de contacto y `relacion` (`titular_voz`, `representante`, `titular_derechos`, `tercero`, `tutor`) solo aparece si el denunciante quiere respuesta; en derechos de autor es obligatorio (elementos completos del aviso, MOD-04). Si ya hay sesión, el reporte se asocia a la cuenta sin pedir correo.
- **Respuesta idéntica** exista o no el objeto y haya o no cuenta del denunciado; se muestra el número de caso (`_id` corto). Sin copia del contenido denunciado, **sin IP**.
- **Plazos mostrados** como objetivo, no promesa: menor, inmediata; abuso de voz, **bloqueo automático e inmediato de la voz** al identificarla y primera revisión humana en 24 h (tope 72 h); derechos de autor, 5 días hábiles; resto, 7 días `[POR COMPLETAR]` (06 MOD-02). Para `menor` y `voz_abuso` se muestra además el correo de contacto del abogado/agente designado `[POR COMPLETAR]` y el enlace a la política de moderación (apelación, contra-aviso). Si la persona deja contacto, el éxito entrega un **enlace personal de seguimiento** (`/reportar/caso/<id>#token`, token en el fragmento; consulta `GET /api/v1/reports/{id}?token=`) que muestra solo el estado del caso.
- **Estados de UI**: formulario, enviando, éxito (con número de caso), error de validación en línea, 429 ("Has enviado varias denuncias; espera unos minutos"; rate limit propio, PRX-04), 503. Accesible: `fieldset/legend`, errores con `aria-describedby`, sin CAPTCHA de terceros (CSP sin recursos externos; si hiciera falta, desafío propio sin cookies).
- **Endpoint**: `POST /api/v1/reports` (ya en 04 §6.2; colección `reportes`, 05 §3.19). Cuerpo `{tipo, relacion, motivo_codigo, objetivo?: {tipo, id?}, descripcion?, contacto?: {correo}, buena_fe: true, dmca?: {elementos_completos, firma}}` (la casilla de buena fe es obligatoria) y respuesta `202 {caso}`; público, sin CSRF de sesión (token anónimo de formulario), con `Idempotency-Key`. El front no tiene vistas de bandeja: la gestión es de admin (06 MOD-03), fuera de §4.14.

### 4.16 Páginas legales públicas (`/legal/*`) y página de cada cambio
Siete páginas bilingües más sus versiones y las páginas de cambios, **todas bajo `/legal/`**. El texto **no se embebe en el front ni se copia a mano**: sale del catálogo versionado de la API (`GET /api/v1/legal/documentos?idioma=`, `GET /api/v1/legal/documentos/{codigo}/{version}?idioma=`; públicas, 04 §6.2; 06 ACE-04), cuya fuente son los archivos de `docs/legal/` publicados con `POST /admin/legal/documentos`. Para SEO y para que funcionen sin JS, la publicación genera además una **instantánea estática** del mismo texto (no del repo directamente) y el cliente la reconcilia con el catálogo. Cada página muestra en la cabecera **versión, `vigente_desde`, idioma y el `sha256` del texto exacto** (con "copiar") y un índice de anclas; el contenido se renderiza como Markdown de subconjunto seguro (sin HTML crudo, §9). Las que aún tienen `[POR COMPLETAR]` no se publican como definitivas hasta la revisión del abogado (§12.8; checklist §11).

| Ruta | Código de catálogo | Archivo fuente |
|---|---|---|
| `/legal/terminos` | `terminos` | `docs/legal/terminos-y-condiciones.md` |
| `/legal/contrato` | `contrato_licencia` | `docs/legal/contrato-de-usuario-licencia-de-uso.md` (se acepta junto con los términos) |
| `/legal/privacidad` | `privacidad` | `docs/legal/politica-de-privacidad.md` |
| `/legal/cookies` | `cookies` | `docs/legal/politica-de-cookies.md` (solo cookie de sesión esencial; sin banner mientras no haya analítica) |
| `/legal/uso-aceptable` | `uso_aceptable` | `docs/legal/politica-de-uso-aceptable.md` |
| `/legal/voz-clonada` | `politica_voz` | `docs/legal/politica-de-voz-clonada-y-consentimiento.md` |
| `/legal/moderacion` | `contenido_moderacion` | `docs/legal/politica-de-contenido-y-moderacion.md` |
| `/legal/<ruta>/<version>` | cualquiera | Versión histórica exacta (la que alguien aceptó), con su hash, para que se pueda verificar una constancia |
| `/legal/cambios/<cambio_id>` | `cambios_documentos` | **Página de cada cambio anunciado** (ver abajo) |

Los textos de la casilla de edad (`mayoria_edad`) y de la atestación de voz (`atestacion_voz`) son fragmentos del catálogo que se muestran dentro de `/registro` y `/app/voz` y tienen su propia página de versión (`/legal/mayoria-edad/<version>`, `/legal/atestacion-voz/<version>`) solo para verificación de hashes; no están en el pie.

**Página de cada cambio** (`/legal/cambios/<cambio_id>`, pública, `noindex`): lo que muestran `vigente_desde`, `tipo_cambio` (`menor` o `sustancial`), `resumen_cambios` (texto plano de qué cambia y por qué, sin tecnicismos), la lista de documentos afectados con enlace a la versión nueva y a la anterior y, cuando existe, una comparación de lo modificado; indica si **requiere reaceptación por clic** y qué ocurre si no se acepta (modo restringido, §4.17). Es la página a la que apunta el correo de aviso (sin enlaces de aceptación ni de acceso directo, 06 ACE-07/COR-08) y el banner. Estado "cambio cancelado" si el admin lo canceló.

Enlaces: el **pie** de la landing y de `/app` los lista todos más "Reportar abuso" (`/reportar`) y el contacto de derechos de autor (09 §6.3); `/registro` enlaza términos, contrato, uso aceptable, moderación, voz clonada, privacidad y cookies; `/app/voz` enlaza `/legal/voz-clonada`; `/app/cuenta` enlaza cada versión aceptada. Son indexables (salvo versiones históricas y cambios) y cada una lleva su `hreflang`. Las rutas cortas anteriores (`/terminos`, etc.) redirigen con 301 a `/legal/...`.

### 4.17 Aceptación de cambios: banner, pantalla de reaceptación y modo restringido
Cuando hay un cambio anunciado (`GET /api/v1/me/legal/pendientes` desde el shell de `/app`, junto a `GET /me`; 04 §6.2, 06 ACE-07/ACE-08):

1. **Banner persistente de cambios anunciados** (`role="status"`, arriba de `/app/*`, no se cierra mientras no se acepte o no pase a vigor; los **menores** sin reaceptación se pueden marcar como vistos con `POST /api/v1/me/legal/avisos/{cambio_id}/visto`). Texto: "Vamos a actualizar [documentos] el [fecha]. [Ver qué cambia] [Aceptar ahora]" y, si el cambio es sustancial, "Hasta esa fecha puedes seguir usando Ferimenty con la versión actual. Puedes **exportar tus datos y cerrar tu cuenta** antes sin penalización." con los botones **[Exportar mis datos]** (`GET /api/v1/me/exportacion`) y **[Cerrar mi cuenta]** (flujo de §4.12, con borrado inmediato opcional). "Ver qué cambia" abre `/legal/cambios/<cambio_id>` (§4.16).
2. **Pantalla de reaceptación por clic** (`/app/legal/aceptar`; se muestra al entrar cuando el cambio ya entró en vigor para este usuario y también si pulsa "Aceptar ahora"): lista los documentos afectados con versión anterior y nueva, el `resumen_cambios`, un enlace a cada texto completo (se abre en el mismo catálogo, con el `sha256`) y un **botón "Acepto los cambios"** (sin casilla premarcada ni aceptación por seguir navegando). Envía `POST /api/v1/me/aceptaciones {cambio_id, items:[{codigo, version, sha256, idioma}]}` con lo recibido del servidor; `409 LEGAL_VERSION_STALE` recarga la lista (puede haber salido una versión nueva). Al aceptar, desaparece el banner y se levanta cualquier restricción. Alternativas visibles en la misma pantalla: **[Exportar mis datos]**, **[Cerrar mi cuenta]** y **[Cerrar sesión]**; nada se borra por no aceptar. Si el cambio afecta la política de voz, el texto aclara que "tus voces permanecen guardadas pero no se podrán usar hasta que aceptes" (política de voz §10).
3. **Modo restringido** (después de la entrada en vigor y sin clic): el login funciona y se pueden **ver los textos, exportar, descargar videos, borrar voces y cuenta y cerrar sesión**, pero cualquier ruta de generar o de usar voces responde **`403 LEGAL_REACCEPT_REQUIRED`**. El front lo trata como un estado global, no como un error de campo: al recibirlo (o al ver `restringido` en `pendientes`) muestra un banner fijo "Para seguir generando videos debes aceptar los cambios" con el botón de aceptar, **desactiva** (`aria-disabled`, con el motivo en texto) "Nuevo proyecto", "Generar", los botones de etapas, regenerar y usar/subir voz, y mantiene habilitados descargar, exportar, borrar y cerrar cuenta. Un trabajo en curso se muestra tal cual; no se cancela por este motivo. Tras aceptar, se reintenta la acción pendiente solo si el usuario vuelve a pulsarla.

## 5. Estados de carga, error y vacío (reglas transversales)

| Situación | Tratamiento |
|---|---|
| Carga inicial de una lista o proyecto | Esqueleto del mismo tamaño (sin salto de diseño), `aria-busy="true"` en la región. |
| Acción corta (guardar, aprobar) | Botón con texto "Guardando..." y deshabilitado; sin spinner decorativo. |
| Trabajo largo | Panel de progreso por SSE: etapa, paso i/n, porcentaje y cola. |
| Vacío | Texto claro y **una** acción: "Aún no tienes proyectos. [Crear el primero]". |
| Error de red | Aviso en línea con [Reintentar]; la lista conserva datos previos. |
| 401 | Se limpia estado local, se guarda la ruta destino (solo ruta interna) y se redirige a `/entrar`. |
| 403 | Pantalla "Sin permiso"; no revela si el recurso existe. |
| 404 | Pantalla "No encontrado" (`noindex`). |
| 409 (etapa corriendo) | Mensaje "Ya hay un trabajo en curso", con [Ver estado] y [Cancelar]. |
| 429 | "Demasiadas solicitudes; reintenta en N s" leyendo `Retry-After`. |
| 5xx / SSE caído | Cinta "Reconectando..." y respaldo a sondeo; sin perder lo ya mostrado. |
| Sin JS | Las páginas públicas funcionan completas; la app muestra un `<noscript>` explicando que requiere JavaScript. |
| Offline | Mensaje de conexión; no hay modo offline (no hay service worker en la primera etapa). |

Los errores del servidor llegan con forma `{ codigo, mensaje_clave }`; el front traduce `mensaje_clave` con el diccionario ES/EN y nunca pinta mensajes crudos del servidor ni trazas.

---

## 6. Tiempo real: SSE y respaldo

- Un `EventSource` por proyecto abierto: `GET /api/proyectos/:id/eventos` (propuesto), mismo origen, cookie de sesión enviada automáticamente. Otro flujo opcional de bajo volumen para el menú (anuncios sin leer, trabajos propios): `GET /api/eventos` (propuesto). Máximo 2 conexiones por pestaña.
- Eventos (nombres propuestos, JSON por línea): `estado` (estado del proyecto), `cola` (`posicion`, `espera_estimada_s`), `progreso` (`etapa`, `paso_actual`, `paso_total`, `porcentaje`, `mensaje`), `escena` (id y `revision` de la escena que cambió), `voice.blocked` (`voz_id`, `caso_id`: la voz del proyecto fue bloqueada por una denuncia; 04 §6.4), `error`, `fin`, `anuncio`, y `ping` de latido cada ~20 s.
- Reconexión automática de `EventSource` con `id:` de evento y `Last-Event-ID` para no perder pasos; en cada reconexión se pide `GET /api/proyectos/:id` y se **reconcilia** el estado (la fuente de verdad es la API, el SSE solo avisa).
- Respaldo: si el SSE falla 3 veces seguidas, sondeo a `GET /api/proyectos/:id/progreso` cada 2-3 s con retroceso exponencial hasta 15 s; se pausa cuando la pestaña está oculta (`visibilitychange`) y se cierra el flujo.
- El proxy debe desactivar el almacenamiento en búfer para este endpoint (coordinar con 04); sin compresión que retrase eventos.
- El tiempo estimado se muestra como rango redondeado hacia arriba ("unos 6 min") a partir de `espera_estimada_s`; si el servidor no sabe, no se inventa: "Calculando...".

---

## 7. Contrato con la API (por pantalla)

Los endpoints heredados del original (§3.4 del 01) conservan su semántica; los marcados **(propuesto)** son nuevos o cambian y se confirman en 04/06. Los de autenticación usan ya los nombres definitivos de 04 §6.2 (`/api/v1/auth/...`, en inglés); el resto conserva por ahora los nombres del original hasta mapearse a 04 §6.2. Toda llamada: mismo origen, `credentials: 'same-origin'`, cabecera `X-CSRF-Token` en métodos no seguros (§9), cuerpo JSON, errores `{codigo, mensaje_clave}`.

| Pantalla | Endpoints que consume |
|---|---|
| Landing | Ninguno (estática). |
| Registro | `GET /api/v1/legal/documentos?idioma=` (catálogo vigente: código, versión, `sha256`, texto), `POST /api/v1/auth/register` `{correo, usuario, contrasena, idioma, mayoria_declarada: true, aceptaciones: [{codigo, version, sha256}]}` con los 8 documentos del alta (400 si falta `mayoria_declarada`; `409 LEGAL_VERSION_STALE` con los documentos vigentes si falta alguno o la versión o el hash no son los vigentes; respuesta idéntica exista o no la cuenta).
| Login único, paso 1 | `POST /api/v1/auth/login` `{correo, contrasena}` -> `{desafio_id}` siempre. Sin parámetro de rol y sin campo de rol en la respuesta. |
| Login, paso 2 y confirmación de correo | `POST /api/v1/auth/login/verify` `{desafio_id, codigo}`; `POST /api/v1/auth/login/resend` `{desafio_id}`; `POST /api/v1/auth/verify-email` `{token|codigo}`. |
| Recuperar contraseña | `POST /api/v1/auth/password/forgot` `{correo}` (respuesta genérica); `POST /api/v1/auth/password/reset` `{token, contrasena}`. |
| Shell de la app (todas) | `GET /api/me` (propuesto: `{usuario, rol, idioma, anuncios_sin_leer, csrf}`), `GET /api/v1/me/legal/pendientes` (banner de cambios y estado restringido), `POST /api/v1/auth/logout`, `GET /api/salud`, `GET /api/eventos` (SSE, propuesto). |
| Lista de proyectos | `GET /api/proyectos` (incluye `estado`, `cola`), `DELETE /api/proyectos/:id`. |
| Creación | `GET /api/presets-estilo`, `GET /api/tonos-guion`, `GET /api/restricciones-guion`, `GET /api/v1/voices` (voces incluidas y propias, `tipo`, `estado` y tope de propias), `GET /api/cuotas` (propuesto: cola y capacidad), `POST /api/proyectos`. |
| Estado del pipeline | `GET /api/proyectos/:id`, `GET /api/proyectos/:id/eventos` (SSE, propuesto), `GET /api/proyectos/:id/progreso` (respaldo), `POST /api/proyectos/:id/etapas/{guion,voz,escenas,ensamblar}` (`voz` y `escenas` se encolan a la vez; `ensamblar` exige ambas), `POST .../correr-automatico`, `POST .../cancelar`, `PATCH /api/proyectos/:id` (editar detalles), `DELETE /api/proyectos/:id`. |
| Revisión de guion | `GET /api/proyectos/:id` (versiones y feedback), `POST /api/proyectos/:id/guion/aprobar`, `POST /api/proyectos/:id/guion/reescribir` (propuesto, solo si el 04 lo admite). |
| Editor de escenas | `GET /api/proyectos/:id`, `PATCH .../nodos/:nodo`, `POST .../nodos`, `DELETE .../nodos/:nodo`, `POST .../nodos/reordenar`, `POST .../nodos/:nodo/regenerar-imagen`, `POST .../nodos/:nodo/regenerar-audio`, `POST .../etapas/ensamblar`, SSE del proyecto, `GET /media/proyectos/:id/{imagenes,audio}/:archivo` (autenticado). |
| Descargas (con rótulo "Generado con IA" y metadatos `ai_generated`, SIN-01/02) | `GET /api/proyectos/:id/renders`, `GET /media/proyectos/:id/renders/:archivo` (`attachment`), `GET /api/proyectos/:id/imagenes.zip` (propuesto), `GET /media/.../imagenes/:nodo.png`. |
| Voz (plural; tope de 3 **propias** por cuenta, las 2 incluidas no cuentan; 04 §6.2) | `GET /api/v1/voices`, `POST /api/v1/voices` (multipart: muestra + `atestacion {texto_version, sha256, idioma, aceptada: true, declaraciones[5]}`; `409 LEGAL_VERSION_STALE`, `409 VOICE_LIMIT`, `409 VOICE_SAMPLE_BLOCKED`), `GET /api/v1/voices/:id/sample` (muestra de 10 s de una incluida, o la propia del dueño; propuesto), `DELETE /api/v1/voices/:id` (solo propias), `POST /api/v1/voices/:id/counter-notice` `{texto, declaracion}`, `GET /api/v1/legal/documentos/atestacion_voz/{version}`; usar una voz bloqueada: `423 VOICE_BLOCKED`. El servidor registra fecha, versión y hash del texto y hash de la muestra; sin IP. |
| Reportar (pública) | `POST /api/v1/reports`, `GET /api/v1/reports/{id}?token=` (04 §6.2; 05 §3.19 `reportes`). Sin sesión; rate limit propio; respuesta idéntica exista o no el objeto. |
| Legal público | `GET /api/v1/legal/documentos?idioma=`, `GET /api/v1/legal/documentos/{codigo}/{version}?idioma=` (texto exacto + `sha256`); la página de un cambio usa los mismos datos más `vigente_desde`, `tipo_cambio` y `resumen_cambios`. |
| Aceptación de cambios | `GET /api/v1/me/legal/pendientes`, `POST /api/v1/me/aceptaciones` `{cambio_id, items:[{codigo, version, sha256, idioma}]}`, `POST /api/v1/me/legal/avisos/{cambio_id}/visto`, `GET /api/v1/me/exportacion` (exportar antes de la entrada en vigor). `403 LEGAL_REACCEPT_REQUIRED` en rutas de generar y de usar voces (modo restringido). |
| Cuenta | `GET /api/v1/me/aceptaciones` (historial paginado), `GET /api/v1/me/aceptaciones/constancia?formato=txt\|pdf`, `GET /api/me`, `PATCH /api/me` (idioma, correo con reverificación), `POST /api/me/contrasena` (propuesto: contraseña actual + nueva; revoca las demás sesiones), `POST /api/me/exportar` (propuesto), `POST /api/me/borrar` (propuesto, pide contraseña + código por correo), `POST /api/auth/salir-todos` (propuesto). |
| Anuncios | `GET /api/anuncios`, `POST /api/anuncios/:id/leido` (propuestos). |
| Admin | `GET /api/admin/cola`, `GET /api/admin/usuarios`, `PATCH /api/admin/usuarios/:id`, `POST/PATCH/DELETE /api/admin/anuncios`, `GET /api/admin/salud`, `POST /api/admin/cola/:trabajo/cancelar` (todos propuestos; para quien no sea admin devuelven el mismo 404 genérico, 06 ADM-07). |

Errores relevantes que el front debe manejar: 400 (validación), 401, 403 (recursos propios ajenos; nunca para rutas admin; **`403 LEGAL_REACCEPT_REQUIRED`** = modo restringido, §4.17), 404, 409 (etapa corriendo / revisión desactualizada; **`LEGAL_VERSION_STALE`** = recargar textos y volver a aceptar, §4.2/§4.11/§4.17; **`VOICE_LIMIT`**; **`VOICE_SAMPLE_BLOCKED`**), **423 `VOICE_BLOCKED`** (voz bloqueada por denuncia, §4.11), 413 (archivo de voz grande), 415, 422, 429 (con `Retry-After`), 503 (sin capacidad). El front **no asume** estados: lee `acciones_permitidas` y `cola` del DTO (propuesto).

---

## 8. Estructura de carpetas del front

Estático, sin paso de compilación para la app; un **generador Python** solo para las páginas públicas bilingües (patrón de la skill, §1). Salida lista para servir en `site/`.

```
front/
├─ generador/                 # Python stdlib; no se despliega
│  ├─ generar.py              # plantillas ES + pares ES→EN; aborta si un par no se usa
│  ├─ plantillas/             # landing, legales (desde docs/legal/), reportar, 404, registro, entrar, verificar, shell de /app
│  └─ pares_es_en.py
├─ site/                      # SALIDA (no editar a mano; sin .bak ni scripts)
│  ├─ index.html  en/index.html  contacto/ 404.html
│  ├─ legal/ (terminos, contrato, privacidad, cookies, uso-aceptable, voz-clonada, moderacion; versiones y cambios)   # generadas desde el catálogo de la API (04 §6.2)
│  ├─ registro/ entrar/ verificar/ reportar/
│  ├─ app/index.html          # shell único (rutas /app/* resueltas en el cliente)
│  ├─ assets/
│  │  ├─ fonts/inter-variable-latin.woff2  OFL-Inter.txt
│  │  ├─ img/                 # WebP responsivos, con width/height
│  │  ├─ icons/sprite.svg
│  │  └─ logos/               # Zeedatik (y Ferimenty cuando exista)
│  ├─ css/ tokens.css  base.css  app.css  publico.css
│  ├─ js/
│  │  ├─ publico.js           # selector de idioma, formularios de auth (mínimo)
│  │  ├─ app.js               # arranque, enrutador por History API, shell
│  │  ├─ nucleo/ api.js  sse.js  sesion.js  i18n.js  dom.js  errores.js  foco.js
│  │  ├─ pantallas/ proyectos.js  nuevo.js  pipeline.js  guion.js  editor.js  voz.js  cuenta.js  anuncios.js  reportar.js
│  │  ├─ admin/ admin.js      # import dinámico, solo si rol = admin
│  │  └─ i18n/ es.json  en.json
│  ├─ robots.txt  sitemap.xml  _headers  _redirects
│  └─ favicons/               # Zeedatik provisional → Ferimenty
├─ pruebas/                   # verificación en navegador (capturas 390/1100/1280)
└─ README.md
```
Notas: módulos ES nativos (`<script type="module" src>`), sin CDN ni librerías; cache-busting `?v=hash` insertado por el generador; `site/app/index.html` y `404` con `noindex`; `tokens.css` copiado tal cual del kit con la ruta de la fuente ajustada.

Idioma: público bilingüe estático (ES en raíz, EN en `/en/`, `hreflang` recíproco); app con diccionarios `es.json`/`en.json` y `lang` actualizado en `<html>`; el idioma se guarda en la cuenta (`PATCH /api/me`) y, para anónimos, en `localStorage` con `try/catch`.

---

## 9. Seguridad del cliente

- **Sin secretos en el front**: ninguna clave, URL interna, token de servicio ni dato de entorno. Todo lo privado vive en el backend. La configuración pública es solo el origen relativo `/api`.
- **Sesión**: cookie `HttpOnly; Secure; SameSite=Lax` (o `Strict` si el flujo del enlace de correo lo permite) emitida por el servidor. **El JS nunca ve el token de sesión**; no se guarda nada de autenticación en `localStorage`/`sessionStorage`. Cierre de sesión y "cerrar en todos" invalidan en servidor.
- **CSRF**: token por sesión devuelto en `GET /api/me`, mantenido solo en memoria y enviado en `X-CSRF-Token` en `POST/PATCH/PUT/DELETE`; el servidor además valida `Origin`/`Host`.
- **Código de acceso** (A2F): se teclea, no viaja en URL ni se guarda en el cliente. **Tokens de enlace** (confirmación de correo, recuperación de contraseña) viajan en el fragmento `#`, se consumen y se borran de la URL; nunca en query ni registrados.
- **Contraseñas**: campos `type=password` con `autocomplete` correcto, sin límite de longitud bajo, se permite pegar, nunca se guardan en `localStorage`/`sessionStorage` ni se escriben en consola o errores; el formulario solo envía por HTTPS y el login no distingue roles ni pistas de admin.
- **Transporte**: todo el front se sirve y llama por HTTPS (HSTS, `upgrade-insecure-requests`, `connect-src 'self'`); no hay recursos ni llamadas en claro. Los enlaces internos entre servicios son cosa del backend (mTLS, doc 06 TLS-xx), no del front.
- **XSS**: todo contenido que venga de usuarios o del LLM (nombre del proyecto, guion, comentarios del crítico, `prompt_imagen`, anuncios, nombres de usuario) se inserta con `textContent`/`createElement`; **prohibido `innerHTML`, `insertAdjacentHTML`, `document.write`, `eval` y `new Function`** (regla verificada con búsqueda en el checklist). Si hay Markdown (anuncios), subconjunto seguro con HTML crudo escapado. Las escenas se muestran **solo como PNG** (`<img>`); el HTML/SVG que genera el LLM **nunca se renderiza en el front**, solo en el Chromium del backend en entorno aislado.
- **CSP estricta** (cabecera en `_headers`/proxy), sin atributos `style` ni manejadores `on*` en línea:
  `default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self' blob: data:; media-src 'self'; font-src 'self'; connect-src 'self'; form-action 'self'; base-uri 'none'; frame-ancestors 'none'; object-src 'none'; upgrade-insecure-requests`. Si algún script en línea fuese inevitable, solo con su hash (se recalcula al cambiar). Además: `Strict-Transport-Security`, `X-Content-Type-Options: nosniff`, `Referrer-Policy: same-origin` (o `no-referrer` en `/verificar`), `Permissions-Policy` restrictiva (sin cámara, micrófono, geolocalización; la voz se **sube como archivo**, no se graba en el navegador en esta etapa), `Cross-Origin-Opener-Policy: same-origin`, `Cross-Origin-Resource-Policy: same-origin`.
- **Medios autenticados**: `/media/...` exige sesión y propiedad (no es lectura pública como en el original local). Las URL no contienen datos sensibles.
- **Redirecciones**: el parámetro de retorno tras login solo admite rutas internas que empiecen por `/app/`; se rechaza todo lo demás (evita open redirect).
- **Enlaces externos**: `rel="noopener noreferrer"`. Cero recursos de terceros (fuentes, analítica, cookies de terceros); por defecto sin analítica.
- **Subida de voz**: validación de tipo/tamaño en cliente solo como ayuda; la validación real es del servidor (MIME real, duración, antivirus/limitación, tope de 3 voces propias). Atestación completa en cada subida, registrada con fecha, versión y hash del texto, sin IP. Los textos legales y sus hashes vienen siempre de la API (no hay texto legal embebido en el bundle; ACE-04).
- **`/reportar`**: formulario sin cuenta; textos del usuario siempre con `textContent`; nunca se muestra el contenido denunciado ni se reenvía al servidor; sin recursos de terceros.
- **Datos personales**: el correo se muestra enmascarado; no se escribe en consola ni en mensajes de error; la consola de producción queda sin logs de datos.
- **Roles**: el front oculta lo de admin pero **no es una barrera**; ningún dato admin se incluye en el bundle público.
- **Anti-automatización**: el registro prevé límite de tasa y campo señuelo; si se añade CAPTCHA, debe ser autoalojado (no de terceros); decidir en 06.

---

## 10. Rendimiento, SEO y accesibilidad

### 10.1 Rendimiento
- Objetivo Lighthouse >= 95 en móvil en páginas públicas; la app prioriza interactividad rápida y estabilidad (sin saltos de diseño).
- Sin framework: JS por módulos nativos, cargados por pantalla (import dinámico); admin y editor se cargan solo cuando se entra. Meta de peso inicial de la landing: JS < 15 KB y CSS < 30 KB (comprimidos).
- Fuente: `inter-variable-latin.woff2` con `font-display: swap` y fallback con métricas ajustadas (ya en tokens); precarga solo de ella.
- Imágenes: WebP/AVIF con `srcset`/`sizes`, `width`/`height` siempre, `loading="lazy"` salvo el héroe, sin upscale, sin EXIF, calidad ~80. Miniaturas de escenas generadas por el servidor (tamaño reducido) en la tira del editor; imagen completa solo de la escena activa.
- Video: `preload="metadata"`, sin autoplay; descarga por `attachment`; soporte de `Range` para poder saltar en el visor.
- Caché por tipo (`_headers`): fuentes 1 año `immutable`; CSS/JS con `?v=hash` y vida corta o larga según hash; imágenes públicas 1 semana; HTML de la app `no-cache`; `/media` `private, max-age` corto con validadores.
- SSE: una conexión, `ping` espaciado, cierre al ocultar pestaña; las listas se actualizan por eventos, no por sondeo.
- Prevención de re-render completo del original: actualizar solo el nodo de DOM que cambia (por ejemplo, una escena).

### 10.2 SEO (solo páginas públicas)
`title` y `description` únicos por página, `canonical`, `hreflang` es/en/x-default, Open Graph/Twitter con imagen 1200x630 (provisional de Zeedatik hasta existir la de Ferimenty), JSON-LD `Organization` (Zeedatik) y `SoftwareApplication` solo con datos verificables (sin `aggregateRating` ni precios inventados), `robots.txt` con `Sitemap:`, `sitemap.xml` con alternativas de idioma y `lastmod`. `/app/*`, `/registro`, `/entrar`, `/verificar`, `/reportar` y `404` con `noindex`; las siete páginas legales sí se indexan y fuera del sitemap. Redirecciones 301 en `_redirects`. Tras publicar: Search Console y expectativas honestas (indexada no es posicionada).

### 10.3 Accesibilidad (WCAG 2.2 AA como meta)
- `lang` correcto, un solo `h1` por vista, jerarquía de encabezados, puntos de referencia (`header`, `nav`, `main`, `footer`), enlace "Saltar al contenido".
- Foco visible siempre (`--focus-ring`); orden de tabulación lógico; sin trampas de foco; los `<dialog>` devuelven el foco al disparador.
- Objetivo táctil >= 48 px (`--control-height`); texto >= 15 px; contraste AA (los tokens ya lo cumplen: 7.9:1 texto secundario, 10:1 sobre campo oscuro); **el estado no depende del color** (§3.3).
- Formularios: `label` visibles, `autocomplete` correcto (`email`, `username`, `current-password`, `new-password`, `one-time-code`), errores asociados (`aria-describedby`, `aria-invalid`), resumen de errores con foco; mensajes `role="alert"` solo para errores, `role="status"` para el resto.
- Progreso: `<progress>` o `role="progressbar"` con `aria-valuenow`; anuncios de cambios de etapa con ritmo limitado (no cada porcentaje).
- Editor: todas las acciones (mover, borrar, regenerar, reordenar) con botón y teclado; reordenar con anuncio de la nueva posición; imágenes de escena con `alt` = la narración resumida.
- Audio/video: controles nativos, sin autoplay; transcripción disponible (la narración está en el guion/escenas); subtítulos quemados opcionales.
- `prefers-reduced-motion`, `prefers-color-scheme` no aplica (el sistema de marca es claro; no se crea modo oscuro) y zoom hasta 200 % sin pérdida ni desbordamiento horizontal.
- Pruebas: teclado completo, lector de pantalla (VoiceOver), 390 px, ~1100 px y 1280 px, en ES y EN.

---

## 11. Checklist de calidad previo a publicar (skill, adaptada a Ferimenty)

1. El generador termina en `OK` (sin "PAR NO ENCONTRADO" ni avisos); nunca se editó HTML generado a mano.
2. `site/` servido en local y renderizado con Chromium en 390, ~1100 y 1280 px, en ES y EN; capturas revisadas (incluidos los estados de carga, vacío, error, cola y SSE caído de la app).
3. Enlaces internos y anclas válidos; sin enlaces rotos ni `href="#"`; el login (ambos pasos) no muestra nada de admin y es idéntico para todos; `/app/admin` y `/api/admin/*` responden el mismo 404 genérico sin rol.
4. Ningún texto < 15 px; sin desbordamiento horizontal; contraste AA; sin atributos `style` ni `on*`; **cero recursos de terceros** en la pestaña de red.
5. Metadatos únicos por página; canonical/hreflang recíprocos; JSON-LD válido; sitemap completo; robots correcto; zonas privadas y 404 con `noindex`.
6. Imágenes con dimensiones, `alt` y peso razonable; sin EXIF; favicon, apple-touch, icon-512 y OG presentes: **los de Ferimenty no existen (PENDIENTE-LOGO)**, por lo que se usan los provisionales de Zeedatik documentados como pendientes.
7. Lighthouse (rendimiento, accesibilidad, buenas prácticas, SEO) >= 95 en páginas públicas; consola sin errores; aXe sin infracciones críticas en las pantallas de la app.
8. Probados de punta a punta: registro con contraseña, login en dos pasos (código erróneo, caducado, reutilizado, 5 intentos agotados, reenvío), recuperación de contraseña, creación de proyecto, ejecución con SSE (desconectar red y reconectar), cola con posición, aprobación de guion, edición y regeneración de una escena, descarga de MP4 y de PNG, subida y borrado de voz, cierre de sesión, exportación y borrado de cuenta, anuncios y vista admin con ambos roles.
9. Sin credenciales ni archivos de trabajo (`.bak`, scripts, mapas de código con rutas internas) en `site/` ni en el repositorio; `.gitignore` al día; búsqueda de `innerHTML|insertAdjacentHTML|eval|document.write` sin resultados.
10. CSP y demás cabeceras presentes en la respuesta real del proxy (no solo en el archivo `_headers`) y verificadas con un analizador; HSTS activo; cookie con `HttpOnly/Secure/SameSite`.
11. Textos sin frases prohibidas ni afirmaciones inventadas (clientes, cifras, precios, privacidad absoluta); pie con "Zeedatik", sin nombre personal; avisos legales revisados por un abogado.
12. **Edad, términos y voz**: el registro no se envía sin la casilla de mayoría de edad (sin premarcar, con el texto de 09 §6.4) ni sin la de aceptación; el envío lleva `idioma`, `mayoria_declarada` y `aceptaciones[{codigo, version, sha256}]` de los 8 documentos tomados del catálogo, y un `409 LEGAL_VERSION_STALE` recarga los textos y desmarca la casilla; se guarda `terminos.{acuerdo_version, aceptado_en, mayoria_declarada, aceptacion_id}` y ningún dato de edad ni IP. `/app/voz` muestra la atestación completa en CADA subida (casilla que se desmarca tras subir), el aviso de prohibición, el tope de 3 voces propias (las 2 incluidas no cuentan, con selector y muestra de 10 s), el botón "Reportar abuso" y el estado `bloqueada` con contranotificación (`423 VOICE_BLOCKED` al usarla); el registro solo guarda fecha, versión y hash.
12b. **Aceptación de cambios**: con un cambio anunciado aparece el banner con exportar y cerrar cuenta; la pantalla de reaceptación exige un clic y envía `cambio_id` e `items`; tras la entrada en vigor sin clic, `403 LEGAL_REACCEPT_REQUIRED` activa el modo restringido (exportar, descargar, borrar y cerrar sesión siguen habilitados); `/app/cuenta` lista el historial de aceptaciones y descarga la constancia (TXT y PDF).
13. **`/reportar` y contenido sintético**: los cuatro tipos de denuncia funcionan sin cuenta y con respuesta idéntica; el rótulo "Generado con IA" aparece en el reproductor, en cada descarga y al compartir, y `ffprobe` muestra los metadatos en el MP4 y en el audio exportado; las siete páginas `/legal/*` publicadas enlazan desde pie y registro, con versión, fecha de vigencia y `sha256`, y su texto es el del catálogo de la API (idéntico al de `docs/legal/` publicado); existen la página de cada versión y la de cada cambio.
14. Documentación al día (README del front, guía del generador, este documento, PRODUCT/DESIGN si cambian) y contrato de API reconciliado con 04/06.

---

## 12. Decisiones abiertas

1. Resuelta: acceso con contraseña + código de un solo uso por correo para todos (06 AUT-09). Sesión: **14 días absolutos y 24 h de inactividad** para usuarios (06 AUT-03; admin 8 h y 60 min, ADM-09), pendiente solo de la confirmación del dueño; código de 8 dígitos (06 AUT-09).
2. Colores funcionales de error/éxito (§3.3): por defecto no se agregan.
3. **PENDIENTE-LOGO**: no hay logos de Ferimenty (nadie los ha creado; el kit solo trae Zeedatik), ni favicon ni OG propios. Falta encargarlos o crearlos (§1).
4. Si la voz podrá grabarse en el navegador (requeriría `Permissions-Policy: microphone=(self)`); por ahora solo subida de archivo.
5. Si el usuario puede pedir reescritura de guion tras el primer ciclo (el original no permite retroceso; ver 01 §2.2).
6. Política de acceso del admin a contenido de usuarios (por defecto: ninguno, solo uso).
7. Plazo real de borrado de datos y copias de seguridad (se muestra en §4.12 con la cifra del 06).
8. Textos legales de `docs/legal/` con `[POR COMPLETAR]` (versiones, plazos, agente DMCA, contacto): revisión del abogado antes de publicar §4.16 y §4.15; si exige IP hasheada en el consentimiento de voz, cambian política, 05, 06 y el texto de §4.11. 10. Orden de implementación en 04 §10.1: registro con aceptaciones en M2; atestación y voces incluidas en M6; reportes, menores, bloqueo de voz y reaceptación en M8.
9. Alta de `POST /api/v1/reports` y de `GET /api/v1/voices/:id/sample` en 04 §6.2 (hoy solo propuestos aquí).
