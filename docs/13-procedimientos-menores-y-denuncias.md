# 13 - Procedimientos operativos: menores y denuncias (voz, derechos de autor, contenido)

> **Estado a 2026-11-25.** Runbook de diseño para la web y la voz clonada; nada de esto se ejecuta en el núcleo local. Los Mermaid se renderizaron sin errores el 2026-11-25. El modo local de réplica de voz (contrato v14) guarda el registro de consentimiento en el equipo de la persona y no incluye aún los procesos de denuncia, bloqueo y retirada de este documento ([política de voz](legal/politica-de-voz-clonada-y-consentimiento.md)).

> **Aviso: runbook operativo y de diseño. NO es asesoría legal.** Lo escribe el equipo técnico a partir de las decisiones del dueño y de los docs 04, 05, 06, 09 y `legal/`. Todo lo marcado **[J]** debe validarlo un abogado antes del lanzamiento (plazos, retenciones, textos de correo, obligaciones de reporte a autoridades). Los plazos son **objetivos**, no promesas contractuales, hasta validarlos con capacidad real.
>
> Los cambios que este documento exigía a 04, 05, 06, 09, 10 y `legal/` **ya se aplicaron** (2026-11-17); la sección 16 queda como lista de verificación (qué se aplicó y dónde).

Estado: borrador de diseño (2026-11-17). Relacionados: 04 §6.2 (API), 05 §3.1 `usuarios`, §3.10 `voces_referencia`, §3.17 `borrados`, §3.19 `reportes`, §9 (retención y derecho al olvido), 06 §4 (VOZ-01..13, EDAD-01..04, MOD-01..07, SIN-01..03, ACE-01..09), 09 §6.5 y §10.3, `legal/politica-de-voz-clonada-y-consentimiento.md`, `legal/politica-de-contenido-y-moderacion.md`, `legal/terminos-y-condiciones.md`.

## 0. Decisiones del dueño que gobiernan este documento

| # | Decisión | Consecuencia de diseño |
|---|---|---|
| D1 | **Menor detectado: se suspende la cuenta y se borra, sin los 7 días de gracia** del borrado normal (05 §9.2). | Saga de borrado inmediato; no hay "papelera" ni enlace de cancelación; hay bloqueo de re-registro. |
| D2 | **Denuncia sobre una voz: se baja y ya.** | Bloqueo automático de la voz al recibir cualquier denuncia con objetivo identificable, sin esperar a un humano. La restitución solo ocurre por decisión humana. |
| D3 (heredada) | Sin fecha de nacimiento, sin IP, sin escanear a todos los usuarios (06 EDAD-01, 05 §10). | La detección es reactiva (denuncias y señales), nunca por perfilado masivo. |
| D4 (heredada) | El admin no escucha ni descarga voces; ve metadatos (05 §3.10, 06 MOD-03). | Toda verificación de una voz se apoya en el registro de consentimiento y en lo que aporten las partes, nunca en escuchar la muestra. |

Dos notas de criterio que el dueño debe conocer:

1. **El borrado de una cuenta es irreversible.** Por eso se separa la *suspensión* (inmediata, reversible, automática) del *borrado* (tras una verificación humana breve, plazo en horas). Esa verificación **no es un periodo de gracia para el usuario**: es el control contra denuncias falsas o errores. Si el dueño prefiere borrar sin verificar, es una decisión suya; se documenta el riesgo en §3.4.
2. **Bloquear una voz de inmediato es abusable** (un competidor o ex pareja puede denunciar para tumbar a un usuario). La mitigación no es esperar, sino: contranotificación (§8), denuncias falsas (§8.8) y decisión humana de restablecer.

---

## PARTE A. MENORES

## 1. Detección

Ferimenty es 18+ por declaración (06 EDAD-01) y **no pide ni guarda edad ni fecha de nacimiento**. Por tanto no existe un "detector de menores": solo canales reactivos.

| Canal | Cómo llega | `reportes.origen` | `motivo_codigo` | ¿Suspensión automática inmediata? |
|---|---|---|---|---|
| Denuncia en `/reportar` (tipo `menor`) | Formulario sin cuenta o con cuenta | `externo` / `usuario` | `usuario_menor_detectado` | No: triage humano en <= 1 h (alerta); suspender si es creíble |
| Aviso de padre/tutor | `/reportar` con `relacion = tutor` o correo legal | `externo` | `aviso_tutor` | **Sí**, si identifica un objetivo (usuario, proyecto o voz) |
| Señal en soporte | Un mensaje a soporte donde el usuario dice o sugiere ser menor | `admin` (lo abre quien atiende) | `usuario_menor_detectado` | **Sí** (lo abre un humano) |
| Declaración del propio usuario | Dice su edad en soporte, en un guion o en `/reportar` | `usuario` / `admin` | `declaracion_propia` (nuevo) | **Sí** |
| Hallazgo del admin | El admin ve metadatos sospechosos al atender otro caso | `admin` | `hallazgo_admin` (nuevo) | **Sí** |
| Filtro automático | El filtro de MOD-05 detecta en una idea o guion una declaración explícita de edad menor | `filtro` | `usuario_menor_detectado` | No: abre caso crítico; humano en <= 1 h |
| Contenido sexual con menores | Cualquier canal | cualquiera | `contenido_sexual_menores` | Ver §3.6 (ruta especial, **no** borrar pruebas a ciegas) |

Reglas de detección:

- **No se escanea a toda la base**, no se estima edad por voz ni por texto de forma masiva, no se piden documentos. El texto de un proyecto solo se mira con `proyecto_ver` auditado, con motivo y el id del caso (05 §9.3).
- **Criterio de "reporte creíble"** (para suspender): (a) identifica una cuenta, proyecto o voz concreta, y (b) cumple una de: viene de un tutor con `contacto`; el propio usuario lo declara; incluye un indicio concreto (no solo "parece joven"); o hay >= 2 reportes independientes. Un reporte anónimo y vago no suspende por sí solo: se pide más información si hay `contacto`, o se cierra como `descartado` con motivo.
- Una declaración de edad en el **registro** ya está cubierta por EDAD-01: no crea cuenta ni registro. Aquí hablamos de cuentas que ya existen.

## 2. Quién decide

| Acción | Quién | Condición |
|---|---|---|
| Abrir el caso | Sistema (denuncia, filtro) o admin | Automática |
| **Suspender** (reversible) | Sistema (casos automáticos de §1) o admin en triage | Sin sesión elevada para la suspensión automática; el admin que suspende a mano usa sesión elevada |
| **Verificar y ordenar el borrado** | **Un admin** con sesión elevada (reautenticación reciente) | Motivo obligatorio en `auditoria_admin`. Un solo admin basta; el dueño puede exigir dos |
| Revertir una suspensión por error | **Dueño** o admin distinto del que suspendió | Solo antes del borrado y con motivo `falso_positivo` |
| Reclamo "soy mayor" (§6) | Dueño (decisión humana) | Nunca automático |
| Notificar a una autoridad | Dueño (con el abogado) | Solo si hay contenido sexual con menores u otra obligación legal [J] |

Si solo hay un admin (el dueño), este rol recae en él; el principio de "distinta persona" se aplica únicamente a las apelaciones cuando haya más de una persona (política de contenido §7).

## 3. Procedimiento

### 3.1 Estados de la cuenta

Estados lógicos pedidos: `activa`, `suspendida_menor`, `borrada`. Mapeo propuesto a 05 §3.1 (`usuarios.estado` hoy: `pendiente_verificacion | activo | suspendido | eliminando`):

| Estado lógico | Valor físico propuesto | Qué ocurre |
|---|---|---|
| `activa` | `activo` | Normal |
| `suspendida_menor` | `suspendido_menor` (valor **nuevo**) + `suspension.motivo_codigo = menor_detectado` + `suspension.caso_id` | Sesiones revocadas, trabajos cancelados, no puede iniciar sesión ni generar, voces bloqueadas, descargas cerradas. **Los datos aún existen** (para poder revertir un falso positivo). |
| `borrada` en curso | `eliminando` con `eliminacion.inmediata = true`, `eliminacion.ejecutar_en = ahora` | La saga de 05 §9.2 corre sin gracia |
| `borrada` | **No existe documento `usuarios`** | Quedan solo: lápida en `borrados`, caso mínimo en `reportes`, fila en `auditoria_admin`, hash en `correos_bloqueados` (§4.1) |

```mermaid
stateDiagram-v2
    [*] --> activa
    activa --> suspendida_menor: reporte creible o declaracion o hallazgo
    suspendida_menor --> activa: falso positivo (dueño u otro admin, con motivo)
    suspendida_menor --> eliminando_inmediato: admin verifica (sesion elevada)
    suspendida_menor --> eliminando_inmediato: vence tope de 72 h sin revertir
    eliminando_inmediato --> borrada: saga completa, sin gracia
    borrada --> [*]
    note right of suspendida_menor
        Sin login, sin sesiones, sin generacion.
        Voces bloqueadas. Reversible solo aqui.
    end note
    note right of borrada
        Sin documento de usuario.
        Queda lapida, caso minimo y hash del correo.
    end note
```

El "tope de 72 h" evita cuentas suspendidas indefinidamente sin decisión: al vencer **se ejecuta el borrado**, salvo que el dueño revierta explícitamente. Es coherente con D1; **[J]** confirmar que borrar por vencimiento es proporcionado.

### 3.2 Flujo de punta a punta

```mermaid
flowchart TD
    A["Entrada: /reportar, tutor, soporte, declaracion, hallazgo admin, filtro"] --> B["Crear caso reportes tipo=menor prioridad=critica"]
    B --> C["Acuse automatico al denunciante si dejo contacto"]
    C --> D{"Creible segun seccion 1?"}
    D -- "No, falta informacion" --> E["Pedir datos o descartar con motivo"]
    D -- "Si" --> F["SUSPENDER: estado=suspendido_menor, revocar sesiones, cancelar trabajos, bloquear voces, cerrar descargas"]
    F --> G["Alerta al admin: caso critico en bandeja"]
    G --> H["Admin con sesion elevada revisa metadatos y caso"]
    H --> I{"Hay indicios suficientes?"}
    I -- "No: falso positivo" --> J["Reactivar cuenta, cerrar caso descartado, avisar a ambos"]
    I -- "Si" --> K["Calcular HMAC del correo e insertar en lista de bloqueo"]
    K --> L["Enviar aviso al usuario (correo es o en) antes de borrar el correo"]
    L --> M["Saga de borrado inmediato: trabajos, archivos, voces, proyectos, sesiones, credenciales, usuario"]
    M --> N["Registrar lapida en borrados y reaplicar en backups"]
    N --> O["Cerrar caso: medida=cuenta_cerrada, auditoria menor_borrar"]
    O --> P["Confirmar al tutor o denunciante (plantilla)"]
    P --> Q["Vaciar contacto y descripcion al cerrar (MOD-07)"]
```

### 3.3 Secuencia técnica (suspensión y borrado)

```mermaid
sequenceDiagram
    participant R as Denunciante
    participant F as Front /reportar
    participant B as Backend
    participant DB as MongoDB
    participant A as Admin
    participant S as Planificador (saga)
    participant M as Correo
    R->>F: Formulario tipo=menor
    F->>B: POST /reports
    B->>DB: insertar reportes (critica)
    B-->>R: Acuse con numero de caso (respuesta identica exista o no el objeto)
    B->>DB: usuarios.estado=suspendido_menor, sesiones revocadas
    B->>A: Alerta (caso critico)
    A->>B: GET /admin/reports/{id} (auditado, sesion elevada)
    A->>B: POST /admin/reports/{id}/minor/decision {decision: borrar, motivo}
    B->>DB: correos_bloqueados (HMAC), borrados.programado (inmediato)
    B->>M: Aviso al usuario y confirmacion al tutor
    B->>S: Encolar saga de borrado
    S->>DB: borrar en orden (05 seccion 9.2)
    S->>DB: borrados.completado, reportes.cerrado
    S-->>A: Evento minor_deleted (sin datos personales)
```

### 3.4 Plazos objetivo (menores)

| Hito | Objetivo | Medida |
|---|---|---|
| Acuse al denunciante | Inmediato (< 1 min), automático | `reportes.creado_en` |
| Suspensión (casos automáticos de §1) | Inmediata (< 5 min) | `suspension.desde` |
| Triage humano y suspensión (casos no automáticos) | <= 1 h; tope 4 h; alerta si > 1 h (MOD-02) | `atendido_en` |
| Verificación y decisión del admin | <= 24 h desde la suspensión | `medida.aplicada_en` |
| Borrado completo (saga) tras la decisión | <= 1 h para BD; <= 24 h para archivos | `borrados.completado_en` |
| **Tope absoluto reporte -> borrado** | **<= 72 h** | Métrica `menores_reporte_a_borrado_h` |
| Confirmación al tutor | <= 72 h desde el borrado | Plantilla A3 |
| Expiración de copias de seguridad | <= 35 días (rotación), con lápida reaplicada (§4.3) | 05 §11 |

**[J]** plazos, y si algún marco (p. ej. RGPD o COPPA "conocimiento real") exige actuar en menos tiempo o conservar algo.

**Riesgo del dueño (D1 sin verificación):** si se borra sin la revisión del admin, un tercero malintencionado puede destruir cuentas con un reporte falso, y el usuario real pierde proyectos. La suspensión inmediata ya protege al posible menor; la verificación evita el daño irreversible. Recomendación: mantener la verificación, con tope de 72 h.

### 3.5 Qué se borra

La saga es la de 05 §9.2 en modo inmediato, con estos puntos explícitos:

| Dato | Se borra | Notas |
|---|---|---|
| `usuarios`, `credenciales`, `sesiones`, `tokens_verificacion` | Sí | |
| `proyectos`, `guiones`, `escenas`, `escena_versiones`, `eventos_progreso`, `trabajos` | Sí | Cancelar trabajos activos primero |
| Archivos de `assets` (PNG, audio, video final) | Sí | Árbol `usuario_id/` |
| `voces_referencia` + muestra + embedding + caché TTS | Sí | Árbol `voces/<usuario_id>/`; copias en workers incluidas (sin caché persistente en worker, 06 VOZ-05) |
| `uso_eventos`, `cuotas_uso`, `anuncios_descartes` | Sí | |
| `reportes` presentados por esa cuenta | `reportante_usuario_id = null`, `contacto` vacío | Ya definido en 05 §9.2 |
| Copias de seguridad (hasta 35 días) | Por rotación; **reaplicar lápidas** al restaurar | §4.3 |

**Qué NO se borra** (mínimo, sin identificar): el caso en `reportes` (sin contenido), la lápida en `borrados`, la fila de `auditoria_admin`, el hash en `correos_bloqueados`.

**Excepción obligatoria [J]:** si el caso incluye **contenido sexual con menores**, no se ejecuta la saga a ciegas: primero se sigue el procedimiento escrito de MOD-06 (notificación a la autoridad y conservación de pruebas fuera de `reportes`, según indique el abogado). Hasta que el abogado lo defina, el procedimiento es: suspender, **congelar sin borrar** (marca `retencion_legal = true` en el caso), avisar al dueño y consultar al abogado el mismo día.

### 3.6 Evidencia mínima que se conserva

| Dato | Se conserva | Plazo | Justificación |
|---|---|---|---|
| `reportes`: `_id`, `tipo`, `motivo_codigo`, `origen`, `creado_en`, `atendido_en`, `cerrado_en`, `medida`, `objetivo.propietario_id` (ObjectId sin referente) | Sí | 12 meses desde el cierre **[J: puede requerirse más para menores]** | Defensa legal, medir plazos, reincidencia, métricas EDAD-03 |
| `auditoria_admin`: quién, cuándo, acción `menor_verificar` / `menor_borrar`, id del caso | Sí | 12 meses (05 §3.15) | Rendición de cuentas |
| `borrados` (lápida) | Sí | 60 días (>= retención de backups 35 d) | Reaplicar borrados |
| Hash HMAC del correo | Sí | §4.1 | Impedir re-registro |
| Correo, nombre de usuario, contenido, voz, IP | **No** | - | Minimización |

Importante: el registro **no** incluye el correo ni el nombre; con el `_id` del usuario ya borrado no se puede reidentificar a nadie.

## 4. Re-registro y backups

### 4.1 Bloqueo del re-registro con el mismo correo

Se guarda un **HMAC-SHA256 del `correo_normalizado`** con una clave secreta del servidor (pepper), **no un hash simple**: un SHA-256 plano de un correo se revierte probando listas de correos. Colección propuesta:

```
correos_bloqueados: {
  _id: ObjectId,
  hmac: BinData(32)        // HMAC-SHA256(pepper, correo_normalizado). Índice único
  motivo_codigo: "menor_detectado" | "cierre_por_reincidencia",
  caso_id: ObjectId,       // reportes._id
  creado_en: Date,
  expira_en: Date          // TTL
}
```

- **Retención propuesta: 24 meses** `[J]`, renovable solo por decisión humana. Justificación de minimización: el objetivo es impedir que el mismo menor se reinscriba de inmediato; no hay motivo para conservarlo indefinidamente (la persona crece, y el dato es un identificador indirecto). El plazo mayor o menor lo fija el abogado.
- Al registrarse, el backend calcula el HMAC del correo y consulta la lista. Si coincide: **responde igual que un registro normal** (AUT-06, sin revelar que el correo está bloqueado) y no crea cuenta; envía (opcional) un correo neutro "No pudimos crear tu cuenta. Si crees que es un error, escribe a [correo legal]". Sin registro del intento (EDAD-01: no se guarda rechazo).
- **Limitación honesta:** quien use otro correo evade el bloqueo. Sin verificación de edad (DAT-10, diferida) no hay solución sin recopilar más datos; se acepta y se documenta.
- El pepper vive en secretos (06) y se rota con re-cálculo imposible (por eso al rotar se mantienen las dos claves hasta que expiren los hashes).

### 4.2 Lista de bloqueo y backups

La lista `correos_bloqueados` y `borrados` se incluyen en los backups; al restaurar se **reaplican lápidas** y se reconstruye la lista antes de reabrir el servicio.

### 4.3 Reaplicar lápidas (política)

Orden obligatorio al restaurar un backup (05 §9.2 punto 5, ampliado):
1. Restaurar en aislamiento (sin tráfico).
2. Unir `borrados` de la copia con `borrados` actual y la de `correos_bloqueados`.
3. Volver a ejecutar la saga para cada `usuario_id` con lápida y volver a borrar voces y archivos.
4. Reaplicar bloqueos de voz y huellas (§10).
5. Solo entonces abrir el servicio. Verificación: consulta que confirme cero documentos de usuarios con lápida.

## 5. Comunicación

Plantillas (borrador **[J]**). Variables: `{caso}`, `{fecha}`, `{correo_legal}`. No incluyen datos del usuario más allá de lo necesario, ni confirman a un tercero que la cuenta existía.

**A1. Acuse al denunciante / tutor (es)**
> Asunto: Recibimos tu reporte (caso {caso})
> Hemos recibido tu reporte. Si identifica una cuenta de Ferimenty, tomamos medidas de inmediato y la revisamos con prioridad. Por privacidad no confirmamos datos de otras personas. Te escribiremos cuando el caso se cierre. Guarda el número de caso {caso}.

**A1 (en)**
> Subject: We received your report (case {caso})
> We have received your report. If it identifies a Ferimenty account, we act immediately and review it as a priority. For privacy we do not confirm details about other people. We will write to you when the case is closed. Keep case number {caso}.

**A2. Al usuario: cuenta suspendida y eliminada (es)**
> Asunto: Tu cuenta de Ferimenty ha sido cerrada
> Ferimenty es un servicio solo para personas mayores de edad. Hemos recibido información que indica que no cumples ese requisito, por lo que hemos suspendido tu cuenta y la eliminaremos junto con tus proyectos, voces y archivos, sin periodo de espera. No podrás volver a registrarte con este correo. Si crees que es un error, escribe a {correo_legal} indicando el caso {caso}; revisaremos tu mensaje, pero la cuenta no se reabrirá sin una decisión humana.

**A2 (en)**
> Subject: Your Ferimenty account has been closed
> Ferimenty is for adults only. We received information indicating you may not meet that requirement, so we suspended your account and will delete it with your projects, voices and files, with no waiting period. You will not be able to register again with this email. If you believe this is a mistake, write to {correo_legal} quoting case {caso}; we will read your message, but the account will not be reopened without a human decision.

**A3. Confirmación al tutor/denunciante (es)**
> Asunto: Caso {caso} cerrado
> Tras revisar tu reporte, si existía una cuenta que cumpliera lo descrito, ha sido eliminada junto con sus datos. No podemos dar más detalles por privacidad. Gracias por avisarnos.

**A3 (en)**
> Subject: Case {caso} closed
> After reviewing your report, if an account matching your description existed, it has been deleted together with its data. We cannot share further details for privacy reasons. Thank you for letting us know.

**A4. Respuesta a quien reclama ser mayor (es)**
> Asunto: Re: caso {caso}
> Hemos recibido tu mensaje. Revisaremos el caso y te responderemos en un máximo de [10 días hábiles]. Mientras tanto, la cuenta no está disponible. No podemos reabrirla ni crear una nueva con el mismo correo sin una decisión humana.

## 6. Si el menor reclama ser mayor

- **No se reabre** la cuenta ni se quita el bloqueo del correo de forma automática ni por un solo correo del interesado.
- Mientras la cuenta está en `suspendido_menor` (antes del borrado): el reclamo llega como mensaje al caso, el admin lo adjunta y el **dueño decide** (revertir o continuar). No se piden documentos de identidad desde la plataforma; si el dueño quiere un control, se hace fuera de banda por el canal legal con lo mínimo y se destruye tras decidir **[J]**.
- Después del borrado: no hay cuenta que reabrir. La persona puede pedir al dueño retirar su hash de la lista de bloqueo (acción `bloqueo_correo_baja`, auditada, con motivo). Por defecto **se deniega** si el caso vino de un tutor; si lo permite, la persona se registra de nuevo declarando 18+ como cualquiera.
- Toda decisión queda en `reportes` (campo `apelacion`) y en `auditoria_admin`.

## 7. Auditoría (menores)

Acciones auditadas en `auditoria_admin` (con `motivo` sin datos personales): `reporte_ver`, `menor_suspender`, `menor_verificar`, `menor_borrar`, `menor_revertir`, `bloqueo_correo_alta`, `bloqueo_correo_baja`, `proyecto_ver` (con id del caso). Los casos `menor` exigen sesión elevada. Las acciones automáticas (suspensión por tutor) las registra el sistema como `actor = sistema`.

---

## PARTE B. DENUNCIAS DE VOZ (Y DE CONTENIDO)

## 8. Denuncias de voz: procedimiento

### 8.1 Canal y quién puede denunciar

- **Canal:** `/reportar` (tipo `voz_abuso`, sin cuenta) y el correo de denuncias **[POR COMPLETAR]** (los correos se transcriben a un caso `reportes`, sin copiar adjuntos de audio).
- **Quién:** (a) la **persona cuya voz es** (`relacion = titular_voz`), (b) su **representante** legal o apoderado (`representante` - valor nuevo), (c) **terceros** que ven un abuso (`tercero`), (d) el propio usuario que revoca (`titular_revoca`, borra su voz directamente), (e) el admin o un filtro.
- Para terceros y representantes no se exige prueba para **bajar** la voz (D2), pero sí se pedirá para **mantenerla bajada tras la contranotificación** (§8.5).

### 8.2 Datos mínimos que se piden

| Dato | Obligatorio | Notas |
|---|---|---|
| Qué se denuncia: id de voz, proyecto o video, o descripción para localizarlo | Sí (al menos uno identificable) | Si no se puede identificar, se pide más datos a `contacto` |
| Motivo (`voz_sin_autorizacion`, `suplantacion`, `titular_revoca`) | Sí | Código, no texto libre |
| Relación con la voz (`titular_voz`, `representante`, `tercero`) | Sí | |
| Correo de contacto | Opcional (sin él no hay acuse ni resolución) | Único lugar con correo; se vacía al cerrar |
| Descripción | Opcional | <= 1000 caracteres; dato personal potencial |
| Declaración de buena fe | Sí | Casilla; disuade denuncias falsas |

No se pide copia del audio denunciado, ni IP, ni documento de identidad. Si la persona identifica su voz como la de una **figura pública o menor**, sube la prioridad (§8.3).

### 8.3 Flujo de punta a punta

```mermaid
flowchart TD
    A["Denuncia de voz: /reportar o correo legal"] --> B["Crear reportes tipo=voz_abuso, prioridad=alta"]
    B --> C["Acuse automatico al denunciante (plantilla B1)"]
    C --> D{"Objetivo identificable?"}
    D -- "No" --> E["Pedir datos a contacto; si no responde, cerrar descartado a los 14 dias"]
    D -- "Si" --> F["BLOQUEO AUTOMATICO: voces_referencia.estado=bloqueada"]
    F --> G["Cancelar trabajos de voz en cola con esa voz; no se puede usar ni descargar muestra"]
    G --> H["Proyectos que la usan: pistas.voz=obsoleta y marca voz_bloqueada"]
    H --> I{"Criterio de retencion de videos (8.4)"}
    I -- "Nivel 2 automatico" --> J["Videos con esa voz: estado retenido (no descargables, sin borrar)"]
    I -- "Solo nivel 1" --> K["Videos siguen disponibles"]
    J --> L["Notificar al usuario subidor (B2) con derecho a contranotificacion"]
    K --> L
    L --> M["Admin revisa en <= 72 h (objetivo 24 h): metadatos y consentimiento, sin escuchar"]
    M --> N{"El usuario contranotifica?"}
    N -- "No en 10 dias" --> O["Resolver: voz borrada, strike, videos retirados"]
    N -- "Si" --> P["Humano decide con las pruebas de ambas partes"]
    P -- "Procede la denuncia" --> O
    P -- "No procede" --> Q["Restablecer voz y videos, cerrar descartado, avisar a ambos"]
    O --> R["Borrado criptografico de muestra y derivados; conservar solo hash"]
    R --> S["Aplicar strikes (8.9) y cerrar con resolucion (B3/B4)"]
```

### 8.4 Qué hace el sistema de forma inmediata y automática

1. `voces_referencia.estado = bloqueada` (nuevo; la muestra y derivados quedan en cuarentena, sin uso ni lectura por workers). Cualquier `POST /projects/{id}/voice` con esa voz responde `423 VOICE_BLOCKED` (problem+json, 04 §6.2).
2. Se cancelan los trabajos de voz en cola o en curso con esa voz.
3. En proyectos que la usan: `pistas.voz = obsoleta` y marca `voz_bloqueada = true` para que el front muestre "audio bloqueado por una denuncia (caso X)". El proyecto, el guion y las escenas se conservan.
4. Se genera un evento SSE `voice.blocked` (04 §6.4) y un correo al usuario (B2).
5. **No** se ofrece descarga de la muestra a nadie (ni siquiera antes: 05 §3.10).

**Criterio para retirar los videos ya generados con esa voz** (el dueño pidió definirlo):

| Nivel | Cuándo | Acción automática | Quién puede cambiarlo |
|---|---|---|---|
| 1 | Siempre | Voz bloqueada; proyectos marcados | - |
| 2 | `motivo = suplantacion` o `titular_revoca`, **o** denunciante con `relacion = titular_voz` o `representante`, **o** sospecha de deepfake íntimo o fraude | Videos con esa voz pasan a `retenido`: no se pueden ver ni descargar, **no se borran**, y su `expira_en` se congela por el tiempo del caso (máx. 60 días) | Admin |
| 3 | Denuncia de `tercero` sin más datos y motivo `voz_sin_autorizacion` | Videos siguen disponibles; el admin decide en la revisión | Admin |
| Cierre (procede) | Resolución a favor del denunciante | Videos retirados y borrados (artefacto, no el proyecto) | - |
| Cierre (no procede) | Resolución a favor del usuario | Videos restablecidos; si su plazo de 21 días venció durante el caso, se avisa y puede regenerarlos | - |

Justificación: el daño de un deepfake circulando es difícil de revertir y el daño de retener un video unos días lo es poco; en cambio, retener todo ante cualquier tercero sin datos castiga demasiado. **[J]** confirmar el criterio y el tope de 60 días.

### 8.5 Contranotificación (derecho del usuario subidor)

**Por defecto la voz sigue bajada hasta que un humano decida.** La contranotificación **no restablece nada por sí sola**.

Por qué conviene ofrecerla aunque el dueño haya decidido "se baja y ya":
- **DMCA §512(g)** exige, para el puerto seguro en material por derechos de autor, avisar al usuario y permitir un contra-aviso con restablecimiento en 10-14 días hábiles si no hay demanda. Para voces por derecho de imagen/voz no aplica DMCA, pero el mismo patrón es una buena práctica y simplifica operar un único flujo.
- **DSA** (si hay usuarios en la UE): art. 16 (notificación y acción), art. 17 (exposición de motivos al usuario afectado) y art. 20/21 (reclamación interna y resolución extrajudicial) [S] **[J]**.
- Protege al servicio frente a denuncias falsas y al usuario frente a una baja injusta; reduce reclamos y riesgos de mala fe.
- Cuesta poco: es un campo de texto y una decisión humana.

Procedimiento:
1. El correo B2 y la pantalla "Voz de referencia" muestran el caso y el botón "Presentar contranotificación" (`POST /voices/{id}/counter-notice`).
2. Contenido: declaración de que la voz es propia o que hay autorización escrita del titular mayor de edad, el nombre del titular tal como quiera declararlo, y (opcional) una descripción de la autorización; **máx. 1500 caracteres**; no se adjuntan archivos de audio ni documentos de identidad.
3. Ventana: **10 días corridos** desde el aviso. Sin respuesta, se resuelve como "procede".
4. Decisión humana en <= 10 días hábiles tras la contranotificación. Si el denunciante es el titular de la voz y niega la autorización, **prevalece la baja** salvo prueba clara de autorización.
5. Contenido de la contranotificación: es dato personal; vive en `reportes.contranotificacion.texto` con `texto_expira_en` (se vacía al cerrar el caso + 90 días, como el DMCA). No se comparte con el denunciante salvo que lo exija la ley **[J]**.

### 8.6 Plazos objetivo (voz)

| Hito | Objetivo |
|---|---|
| Acuse al denunciante | Inmediato, automático |
| Bloqueo de la voz | Inmediato (< 5 min), automático, si el objetivo es identificable |
| Aviso al usuario subidor | <= 1 h |
| Primera revisión humana (`atendido_en`) | <= 24 h objetivo; tope 72 h (MOD-02) |
| Ventana de contranotificación | 10 días corridos |
| Decisión humana tras contranotificación | <= 10 días hábiles |
| Borrado de embedding y caché tras cierre "procede" | <= 24 h |
| Borrado de la muestra normalizada | <= 7 días tras el cierre (ventana de apelación) |
| Borrado en backups | <= 35 días (rotación, lápidas) |

### 8.7 Muestra, embedding y huella

| Elemento | Durante el caso | Si procede (se baja) | Si no procede |
|---|---|---|---|
| Embedding y caché TTS | En cuarentena (sin uso) | **Borrado criptográfico/eliminación** <= 24 h | Se restablecen |
| Muestra normalizada | En cuarentena | Borrado <= 7 días tras el cierre | Se restablece |
| Copias en workers y backups | - | Lápida de voz reaplicada al restaurar | - |
| **Huella** SHA-256 de la muestra (ya está en `consentimiento.muestra_sha256`) | Se conserva | Se conserva en `huellas_bloqueadas` **24 meses** **[J]** para rechazar la misma muestra si se vuelve a subir | Se elimina |

- **Borrado criptográfico:** si 10 define cifrado por archivo con clave propia, destruir la clave basta; si no, se sobrescribe/elimina el archivo y la rotación de backups cubre el resto. Se pide a 10 que decida (§16).
- Limitación: la huella SHA-256 solo detecta el mismo archivo exacto; recodificar lo evade. Una comparación por similitud usaría el embedding (dato biométrico) y no se propone en el MVP. El antiabuso más fuerte es el tope de 3 voces (VOZ-08), la señal de muestra repetida (VOZ-09), la atestación por subida (VOZ-01) y, en Post, la detección de famosos (VOZ-04) y la frase de verificación.
- No se guarda el embedding de una voz denunciada tras cerrar el caso (sería conservar un dato biométrico sin base).

### 8.8 Denuncias falsas y abuso del canal

- Un caso `descartado` con evidencia de mala fe (el denunciante autenticado o con correo recurrente) suma un `strike` de denunciante; a 3 en 12 meses se limita su acceso a `/reportar` (rate limit reducido; el canal por correo sigue abierto) **[J]**.
- No se castiga la denuncia errónea de buena fe.
- Para DMCA, un aviso falso puede acarrear responsabilidad del denunciante (§512(f)) [S] **[J]**; el aviso exige declaración bajo pena de perjurio.
- El denunciante nunca recibe datos del usuario denunciado.

### 8.9 Reincidencia: strikes y baneo (usuario subidor)

Un strike se cuenta por caso **resuelto a favor del denunciante** con `objetivo.propietario_id` (consulta sobre el índice de 05 §3.19). Caduca a los 12 meses del cierre.

| Strike | Efecto |
|---|---|
| 1 | Voz borrada, aviso formal con el texto de la política |
| 2 (en 12 meses) | Voz borrada y **no puede subir voces 90 días**; correo de advertencia |
| 3 (en 12 meses), o 1 por motivo grave (deepfake íntimo, fraude, suplantación con daño, menor) | **Baneo**: cuenta suspendida y borrada con la saga de 05 §9.2 (con gracia o sin ella: decisión del dueño), hash del correo en `correos_bloqueados` con motivo `cierre_por_reincidencia` |

Los strikes de derechos de autor son una **política de infractor reincidente** separada pero igual de estructura (N = 3, DMCA §512(i)) **[J]**. Nota: si la cuenta se borra, los strikes se pierden; por eso el hash del correo se bloquea en los baneos.

### 8.10 Auditoría (voz)

`voz_bloquear` (sistema), `voz_restablecer`, `voz_borrar`, `video_retener`, `video_liberar`, `contranotificacion_registrar`, `reporte_ver`, `reporte_resolver`, `reporte_descartar`, `strike_aplicar`. Todas con `motivo` sin datos personales y el id del caso. Ninguna ruta devuelve audio (MOD-03).

### 8.11 Plantillas de correo (voz)

**B1. Acuse al denunciante (es)**
> Asunto: Denuncia recibida (caso {caso})
> Hemos recibido tu denuncia sobre una voz. Si podemos identificarla, ya la hemos retirado preventivamente mientras la revisamos. Una persona revisará el caso en un plazo objetivo de 72 horas y te informaremos de la resolución. Número de caso: {caso}. Aviso: esto no es asesoría legal.

**B1 (en)**
> Subject: Report received (case {caso})
> We have received your report about a voice. If we can identify it, we have already taken it down as a precaution while we review it. A person will review the case within a target of 72 hours and we will tell you the outcome. Case number: {caso}. Note: this is not legal advice.

**B2. Al usuario: voz retirada (es)**
> Asunto: Hemos retirado preventivamente una de tus voces (caso {caso})
> Hemos recibido una denuncia sobre la voz «{etiqueta}» (motivo: {motivo}). Mientras una persona la revisa, la voz está **bloqueada**: no se puede usar para nuevos audios{y los videos generados con ella están retenidos, si aplica}. Tus proyectos y guiones se conservan, con el audio marcado.
> Si la voz es tuya o tienes autorización escrita de su titular, puedes presentar una **contranotificación** en los próximos 10 días desde "Voz de referencia". La voz seguirá bloqueada hasta que una persona decida; presentarla no la restablece por sí sola. Si no respondes, la denuncia se resolverá con la información disponible.
> Recuerda que subir una voz sin derecho puede tener consecuencias legales y la reincidencia puede cerrar tu cuenta.

**B2 (en)**
> Subject: We have temporarily removed one of your voices (case {caso})
> We received a report about your voice "{etiqueta}" (reason: {motivo}). While a person reviews it, the voice is **blocked**: it cannot be used for new audio{and videos made with it are on hold, if applicable}. Your projects and scripts are kept, with the audio flagged.
> If the voice is yours or you have written authorization from its owner, you can file a **counter-notice** within 10 days from "Reference voice". The voice stays blocked until a person decides; filing does not restore it by itself. If you do not respond, the report will be resolved with the information available.
> Uploading a voice without the right to do so may have legal consequences and repeat cases may close your account.

**B3. Resolución al usuario (es)**
> Asunto: Resolución del caso {caso}
> {Procede: Tras revisar el caso, la voz «{etiqueta}» ha sido eliminada junto con sus datos y los videos asociados han sido retirados. Se ha registrado un aviso en tu cuenta (aviso {n} de 3).}
> {No procede: Tras revisar el caso, no encontramos motivo para mantener la baja. La voz y los videos asociados han sido restablecidos.}
> Puedes pedir una revisión de esta decisión respondiendo a este correo en 14 días; la revisará otra persona cuando sea posible.

**B3 (en)**
> Subject: Outcome of case {caso}
> {Upheld: After review, the voice "{etiqueta}" has been deleted with its data and related videos have been removed. A notice has been recorded on your account (notice {n} of 3).}
> {Not upheld: After review, we found no reason to keep the voice down. The voice and related videos have been restored.}
> You may request a review by replying within 14 days; another person will review it where possible.

**B4. Resolución al denunciante (es/en)**
> ES: Tu caso {caso} está cerrado. Hemos {retirado la voz / no hemos podido confirmar el abuso y la voz sigue disponible}. Gracias por avisarnos.
> EN: Your case {caso} is closed. We have {removed the voice / been unable to confirm abuse and the voice remains available}. Thank you for letting us know.

## 9. Contenido prohibido y derechos de autor (resumen)

Mismo canal, mismo caso `reportes`, mismo patrón: **acuse -> medida preventiva -> aviso al usuario -> revisión humana -> resolución**.

| Tipo | Medida preventiva automática | Plazo de primera respuesta | Notas |
|---|---|---|---|
| `contenido` (violencia, odio, acoso, fraude) | Ninguna automática (salvo filtro MOD-05 que ya bloquea el trabajo) | 7 días | El admin ve el proyecto solo con `proyecto_ver` auditado; medidas de política §3.3 |
| `contenido_sexual_menores` | Suspender cuenta y congelar sin borrar; ruta de §3.5 | Inmediata | Notificar a la autoridad según abogado [J] |
| `derechos_autor` (DMCA / DSA art. 16) | Retirada expedita **solo si** `dmca.elementos_completos = true` (política §5.1) | 5 días hábiles | Aviso al usuario, contra-aviso, restablecimiento en 10-14 días hábiles si el denunciante no acredita una demanda [S] **[J]**; N avisos válidos -> cierre de cuenta |
| `voz_abuso` | Bloqueo automático (§8) | 24-72 h | Es el flujo principal |

Resumen del flujo DMCA:

```mermaid
flowchart LR
    A["Aviso de derechos de autor"] --> B{"Elementos completos?"}
    B -- "No" --> C["No se tramita; pedir los datos faltantes"]
    B -- "Si" --> D["Retirar el material (video/proyecto)"]
    D --> E["Avisar al usuario con copia del aviso"]
    E --> F{"Contra-aviso valido?"}
    F -- "No" --> G["Cierre; strike de infractor"]
    F -- "Si" --> H["Reenviar al denunciante; esperar 10-14 dias habiles"]
    H --> I{"Demanda acreditada?"}
    I -- "Si" --> G
    I -- "No" --> J["Restablecer el material"]
```

El agente designado de derechos de autor y su registro ante la Oficina de Copyright son prerrequisito del puerto seguro **[J]**.

---

## PARTE C. OPERACIÓN

## 10. Matriz de responsabilidades

D = decide, E = ejecuta, I = informado, A = automático.

| Actividad | Dueño | Admin | Sistema |
|---|---|---|---|
| Recibir y registrar denuncia | I | I | A |
| Acuse al denunciante | - | - | A |
| Suspender cuenta (menor, creíble) | D (si no hay admin) | E (triage) | A (casos automáticos) |
| Verificar y ordenar borrado de menor | D | E | - |
| Ejecutar saga de borrado | - | - | A |
| Bloquear voz por denuncia | - | I | A |
| Retener videos (niveles 2 y 3) | - | D | A (nivel 2) |
| Decidir contranotificación | D (en disputa) | D | - |
| Aplicar strike | - | E | A (cálculo) |
| Baneo por reincidencia | D | E | - |
| Quitar hash del correo (reclamo mayor) | D | E | - |
| Notificar a autoridad | D (con abogado) | - | - |
| Reaplicar lápidas tras restauración | I | E | A |
| Revisar métricas trimestrales | D | E | - |

## 11. Checklist operativo

**Al recibir un caso de menor**
- [ ] Caso `reportes` creado con prioridad crítica y acuse enviado.
- [ ] Credibilidad evaluada (§1); si procede, cuenta en `suspendido_menor` y sesiones revocadas.
- [ ] Admin con sesión elevada abre el caso (`reporte_ver` auditado).
- [ ] Decisión registrada: borrar o revertir (motivo sin datos personales).
- [ ] Si es contenido sexual con menores: congelar y consultar al abogado antes de borrar.
- [ ] HMAC del correo insertado en `correos_bloqueados`.
- [ ] Aviso al usuario enviado **antes** de que el correo se borre.
- [ ] Saga completada; `borrados.completado_en` presente; cero archivos en `usuario_id/` y `voces/<usuario_id>/`.
- [ ] Confirmación enviada al tutor/denunciante; `contacto` y `descripcion` vaciados al cerrar.

**Al recibir una denuncia de voz**
- [ ] Caso `voz_abuso` creado y acuse enviado.
- [ ] Voz en `bloqueada`; trabajos cancelados; proyectos marcados.
- [ ] Criterio de videos aplicado (nivel 1, 2 o 3).
- [ ] Usuario notificado con aviso de contranotificación.
- [ ] Revisión humana dentro de 72 h (sin escuchar la muestra).
- [ ] Ventana de 10 días vigilada; decisión registrada.
- [ ] Si procede: embedding borrado <= 24 h, muestra <= 7 días, huella guardada, strike aplicado, videos retirados.
- [ ] Si no procede: voz y videos restablecidos y ambos avisados.

**Mensual / trimestral**
- [ ] Verificar que ningún caso crítico supere 1 h ni de voz supere 24 h sin atender (alertas).
- [ ] Simulacro de borrado de cuenta de menor y de bloqueo de voz.
- [ ] Revisar casos `menor` por trimestre (EDAD-03) y strikes activos.
- [ ] Probar restauración de backup con reaplicación de lápidas.
- [ ] Revisar expiración de `correos_bloqueados` y `huellas_bloqueadas`.

## 12. Tabla de plazos objetivo (consolidada)

| Caso | Acuse | Medida preventiva | Primera revisión humana | Resolución | Borrado de datos |
|---|---|---|---|---|---|
| Menor (tutor/declaración/hallazgo) | < 1 min | < 5 min | <= 1 h | <= 24 h tras suspender | BD <= 1 h, archivos <= 24 h; tope 72 h total |
| Menor (denuncia de tercero) | < 1 min | tras triage <= 1 h (tope 4 h) | <= 1 h | <= 24 h tras suspender | igual |
| Voz | < 1 min | < 5 min | <= 24 h (tope 72 h) | <= 10 días hábiles tras contranotificación | embedding <= 24 h, muestra <= 7 días |
| Derechos de autor | < 1 min | retirada tras aviso completo | <= 5 días hábiles | contra-aviso: 10-14 días hábiles [S] | videos retirados al cierre |
| Contenido | < 1 min | según gravedad | <= 7 días | - | según medida |

## 13. Métricas

| Métrica | Fuente | Alerta |
|---|---|---|
| `reportes_edad_maxima_seg{prioridad}` | `reportes` | critica > 3600 s; alta de voz > 86400 s |
| `menores_reporte_a_borrado_h` | `reportes` + `borrados` | > 72 |
| `menores_casos_por_trimestre` | `reportes.tipo = menor` | >= 2 -> disparador EDAD-03 |
| `menores_falsos_positivos` | casos `menor` descartados | > 20 % revisar criterio |
| `voces_bloqueadas_total`, `voces_restablecidas_total` | `voces_referencia`, `reportes` | Tasa de restablecimiento alta -> denuncias falsas |
| `voz_tiempo_a_bloqueo_seg` | `reportes.creado_en` -> `medida.aplicada_en` | > 300 s |
| `contranotificaciones_total`, `contranotificaciones_aceptadas_total` | `reportes` | seguimiento |
| `strikes_activos`, `baneos_total` | `reportes` | seguimiento |
| `tombstones_reaplicados_total` | restauraciones | debe ser >= `borrados` |
| `correos_bloqueados_total` | colección | tamaño |

## 14. Pruebas de aceptación

1. **Menor por aviso de tutor.** Given una cuenta activa con proyectos y una voz, When llega un reporte `aviso_tutor` con `relacion = tutor` e identifica la cuenta, Then en < 5 min `estado = suspendido_menor`, las sesiones están revocadas, el login falla, la voz está bloqueada y hay un caso crítico en la bandeja.
2. **Verificación y borrado.** Given esa cuenta suspendida, When un admin con sesión elevada ordena borrar, Then en <= 24 h no existen documentos en `usuarios`, `credenciales`, `proyectos`, `voces_referencia`, ni archivos de `usuario_id/` y `voces/<usuario_id>/`; existen la lápida, el caso mínimo, la auditoría y el HMAC del correo; no hubo gracia ni enlace de cancelación.
3. **Re-registro bloqueado.** Given el correo borrado por menor, When alguien intenta registrarse con él, Then no se crea cuenta, la respuesta es indistinguible de un registro normal y no se guarda registro del intento.
4. **Backup y lápidas.** Given un backup anterior al borrado, When se restaura, Then antes de abrir el servicio se reaplican las lápidas y la cuenta borrada no existe.
5. **Reclamo de mayoría.** Given una cuenta en `suspendido_menor`, When el usuario escribe diciendo que es mayor, Then la cuenta sigue suspendida hasta una decisión humana registrada.
6. **Falso positivo.** Given una cuenta suspendida por un reporte, When el dueño revierte con motivo `falso_positivo` antes del borrado, Then la cuenta vuelve a `activo` y el caso queda `descartado` con auditoría.
7. **Reporte anónimo vago.** Given un reporte anónimo sin objetivo concreto, When llega, Then no se suspende ninguna cuenta y se cierra o se pide más información.
8. **Voz denunciada.** Given una voz `lista` usada en dos proyectos, When llega una denuncia `voz_sin_autorizacion` con objetivo identificable, Then en < 5 min la voz está `bloqueada`, `POST .../voice` con ella responde `423 VOICE_BLOCKED`, los proyectos muestran `voz_bloqueada`, y el usuario recibe B2.
9. **Voz de suplantación.** Given una denuncia `suplantacion` del titular, When se bloquea la voz, Then los videos con esa voz pasan a `retenido` (no descargables, no borrados).
10. **Contranotificación no restablece.** Given una voz bloqueada, When el usuario presenta contranotificación, Then la voz sigue `bloqueada` hasta que un admin la restablezca con motivo.
11. **Resolución que procede.** Given una denuncia resuelta a favor, Then el embedding se elimina en <= 24 h, la muestra en <= 7 días, solo queda la huella, se aplica el strike y los videos se retiran.
12. **Subida repetida.** Given una huella bloqueada, When se sube el mismo archivo, Then se rechaza con un código sin detalles.
13. **Reincidencia.** Given un usuario con 2 strikes vigentes, When llega un tercero a su favor, Then la cuenta se suspende, se borra con la saga y el hash de su correo entra en `correos_bloqueados`.
14. **Admin y audio.** Given un caso de voz, When un admin intenta obtener la muestra, Then ninguna ruta la devuelve y solo se registran metadatos.
15. **DMCA incompleto.** Given un aviso sin todos los elementos, Then no se retira nada y se piden los faltantes; con todos, se retira y se avisa al usuario.
16. **Minimización.** Given un caso cerrado, Then `contacto` y `descripcion` están vacíos (90 días en derechos de autor) y no hay IP ni contenido en ningún documento ni log.

## 15. Puntos para el abogado [J]

1. Plazos de acción para menores (72 h tope, 24 h de verificación) y si borrar por vencimiento es proporcionado.
2. Obligación de conservar pruebas y de notificar a autoridad en contenido sexual con menores (NCMEC/18 U.S.C. 2258A u otro) y que **no** se borre a ciegas.
3. Retención del registro mínimo de casos de menores (12 meses vs. más).
4. Lista de bloqueo por HMAC de correo: base legal, plazo (24 meses) y compatibilidad con RGPD/minimización.
5. COPPA "conocimiento real": efecto de recibir un aviso de tutor sobre la obligación de borrar y notificar.
6. Si la verificación mediante correo del tutor es suficiente, y si confirmar al tutor sin revelar la cuenta cumple el deber de información.
7. DMCA §512(g), (i), (f); agente designado y registro; N de la política de reincidencia.
8. DSA art. 16, 17, 20, 21: si se aplica y qué debe incluir la exposición de motivos.
9. Si la contranotificación en voces es obligatoria o solo recomendable, y si debe compartirse el texto con el denunciante.
10. Retención de huella de voz bloqueada (24 meses) y si la huella cuenta como dato personal.
11. Criterio y tope de 60 días para retener videos (nivel 2).
12. Textos de plantillas A1-A4 y B1-B4 y su idioma.
13. Retención del consentimiento de voz tras el borrado (política de voz §3 indica que el abogado puede exigirla).
14. Pérdida de strikes al borrar la cuenta; permitir hash de correo para baneos.
15. Leyes de voz/imagen y deepfakes por país (Illinois, Tennessee, California, etc.).

## 16. Cambios requeridos en otros documentos (APLICADOS el 2026-11-17)

Estado: aplicados en 04 §6.2/§6.4/§10, 05 §3.1/§3.9/§3.10/§3.15/§3.17/§3.19/§3.23-3.24/§9/§11, 06 (EDAD-02, EDAD-04, MOD-01..07, VOZ-04..06, VOZ-10, VOZ-13), 09 §6.5/§8/§11/§12.9, 10 §2.5/§2.9/§4.3 y `legal/` (voz §5/§7/§11, contenido §3-§6, términos 3/6/11/12, privacidad §3/§5/§8/§10, uso aceptable, contrato). Decisiones de unificación al aplicarlos: estado de voz denunciada = **`bloqueada`** (un solo término; `suspendido_menor` solo para cuentas); error `423 VOICE_BLOCKED` (no `409 voz_bloqueada`); evento SSE `voice.blocked`; el catálogo físico sigue llamándose `voces_referencia`, con `tipo: incluida|propia`. El texto original de la lista se conserva abajo como referencia.

**04 (API y estados)**
- §6.2 añadir: `POST /reports` (público, tipo, relación, motivo_codigo, objetivo, contacto?, descripcion?, declaración de buena fe), `GET /reports/{id}?token=` (estado del caso para quien dejó contacto), `POST /voices/{id}/counter-notice`, `GET /voices` con `estado` y `caso_id` cuando está `bloqueada`.
- §6.2 Administración: `GET /admin/reports`, `GET /admin/reports/{id}`, `POST /admin/reports/{id}/minor/decision` `{decision: borrar|revertir, motivo}`, `POST /admin/reports/{id}/resolve`, `POST /admin/voices/{id}/restore`, `POST /admin/videos/{id}/hold|release`, `POST /admin/blocklist/email/remove`.
- Error `409 voz_bloqueada` en `POST /projects/{id}/voice`; evento SSE `voz_bloqueada`; estado de cuenta `suspendido_menor` rechaza login con respuesta genérica.
- Tareas del planificador: expiración de `correos_bloqueados`/`huellas_bloqueadas`, tope de 72 h de `suspendido_menor`, recolector de caso; puerto `ReportRepository` con operaciones de bloqueo y strikes.
- M8: incluir estas rutas y simulacros.

**05 (datos)**
- `usuarios.estado`: añadir `suspendido_menor`; `suspension.caso_id`; `eliminacion.inmediata: bool`.
- `voces_referencia.estado`: añadir `bloqueada` (más `bloqueo: {caso_id, desde}`).
- `reportes`: nuevos `motivo_codigo` (`declaracion_propia`, `hallazgo_admin`, `aviso_soporte`), `contacto.relacion = representante`, campos `contranotificacion {recibida_en, texto, texto_expira_en, decision}`, `acuse_enviado_en`, `retencion_legal`, `apelacion`, `strike: bool`; `medida.codigo`: `voz_bloqueada`, `videos_retenidos`, `cuenta_suspendida_menor`; `estado` sin cambios.
- Colecciones nuevas: `correos_bloqueados` (HMAC, 24 meses, TTL) y `huellas_bloqueadas` (SHA-256 de voz, 24 meses, TTL); incluirlas en §9.1, §9.2 (qué permanece) y §11 (reaplicar).
- `assets.estado = retenido` para video con retención; `expira_en` congelable.
- `auditoria_admin`: acciones de §7 y §8.10. `borrados.motivo = menor_detectado`.

**06 (seguridad)**
- EDAD-02: precisar suspensión inmediata y verificación en <= 24 h con tope de 72 h; añadir EDAD-04 (lista de bloqueo por HMAC con pepper y retención).
- MOD-02: plazos de este doc; MOD-06: ruta de contenido sexual con menores (congelar, no borrar); MOD-07: contranotificación con `texto_expira_en`.
- VOZ-04/VOZ-05: bloqueo automático por denuncia, huella en lista, borrado criptográfico; VOZ-06: acciones nuevas de auditoría.
- Checklist §10: casillas EDAD-04 y simulacros.

**09 y `legal/`**
- 09 §6.5: reflejar suspensión+verificación+bloqueo de correo; §12.9: contranotificación.
- Política de voz §7: bloqueo inmediato y plazos; contenido y moderación §4-§5: contranotificación y strikes; términos: cláusula de baja inmediata, bloqueo de correo y reincidencia.
- Política de privacidad: `correos_bloqueados` y `huellas_bloqueadas` como datos retenidos con su plazo.

**10 (almacenamiento)**: cifrado por archivo para borrado criptográfico de voces; congelar `expira_en` de videos retenidos; rotación de backups con reaplicación de lápidas.

**README**: añadir la fila 13 y las decisiones D1 y D2.

## Nota del modo local (contrato v14)

La réplica de voz del modo local aplica la atestación y la mayoría de edad de este procedimiento, pero no hay servidor que reciba denuncias ni bloquee voces: el registro (versión y huella del texto, fecha UTC, declaraciones y huella de la muestra, sin IP) vive en el equipo y la persona borra su voz con «Olvidar esta voz». Los pasos de §8 (bloqueo, retención, contranotificación) siguen siendo del servicio web. Ver [voz-clonacion-diseno](voz-clonacion-diseno.md).
