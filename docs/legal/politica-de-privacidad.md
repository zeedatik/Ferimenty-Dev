# Política de Privacidad de Ferimenty (Aviso de Privacidad)

> **BORRADOR. Debe revisarlo un abogado antes de publicarse. No es asesoría legal.** `[POR COMPLETAR]` marca datos faltantes. Este texto debe servir como aviso de privacidad (México, LFPDPPP) y como información del art. 13 del RGPD; el abogado debe ajustarlo a la jurisdicción real. Los datos y plazos reflejan los documentos técnicos 05 (modelo de datos) y 06 (seguridad). Si cambia el diseño, hay que actualizar este texto.

**Versión:** [POR COMPLETAR] · **Última actualización:** [POR COMPLETAR]

## 1. Responsable del tratamiento

**[POR COMPLETAR: razón social o nombre completo]**, domicilio **[POR COMPLETAR]**, **[POR COMPLETAR: país]**. Contacto de privacidad y ejercicio de derechos: **[POR COMPLETAR: correo]**. Delegado de protección de datos / persona encargada: **[POR COMPLETAR: si procede]**. Representante en la UE (si aplica): **[POR COMPLETAR]**.

## 2. Resumen

- Solo pedimos **correo**, **nombre de usuario** y **contraseña**. No pedimos nombre real, teléfono, dirección ni fecha de nacimiento.
- Servicio solo para **mayores de 18 años**.
- **No guardamos tu dirección IP** de forma persistente ni usamos analítica ni publicidad de terceros.
- Tu **voz** se trata como dato sensible: solo con consentimiento, solo para ti, con borrado a petición y automático.
- **No usamos tu contenido ni tu voz para entrenar modelos** y no los vendemos ni compartimos.

## 3. Datos que tratamos, para qué y con qué base

| Datos | Finalidad | Base jurídica (RGPD) / fundamento | Cuándo se borran |
|---|---|---|---|
| Correo, nombre de usuario | Crear y gestionar tu cuenta, enviarte códigos de verificación y avisos del Servicio | Ejecución del contrato; consentimiento (México: consentimiento / necesidad para la relación jurídica) | Al borrar la cuenta (7 días de gracia); cuentas sin verificar a los 7 días |
| Hash de contraseña (Argon2id) | Autenticación | Ejecución del contrato | Al borrar la cuenta |
| **Registro de aceptaciones**: por cada documento que se te muestra (casilla de mayoría de edad, términos, contrato de licencia, uso aceptable, contenido y moderación, privacidad, voz, cookies) y por cada cambio o subida de voz: fecha y hora UTC, versión, huella (SHA-256) del texto exacto, idioma y tipo de acción (registro, reaceptación, aviso enviado o visto, atestación de voz). **Sin IP, sin dispositivo y sin tu correo en el registro** | Acreditar qué aceptaste y cuándo (incluido el requisito de edad); defender o ejercer reclamaciones | Interés legítimo (RGPD art. 6.1.f), obligación de acreditar el consentimiento (art. 7.1) y defensa de reclamaciones (art. 17.3.e) | **Mientras tengas cuenta y [5] años después de cerrarla** [POR COMPLETAR: confirmar con abogado]; después solo queda un identificador interno sin tus datos |
| Sesión (identificador hasheado, clase gruesa de navegador, fechas) | Mantener la sesión y mostrarte tus dispositivos | Ejecución del contrato / interés legítimo en seguridad | Hasta 14 días absolutos o 24 horas de inactividad |
| Fecha del último acceso (a nivel de día), contadores de uso y cuotas | Aplicar límites y evitar abusos | Interés legítimo | Contadores de uso 35 días; cuotas 13 meses; se borran con la cuenta |
| Tus ideas, guiones, escenas, imágenes y audio generados | Prestarte el Servicio | Ejecución del contrato | Con el proyecto o la cuenta; proyectos inactivos con aviso a los 12 meses y borrado a los 18 [POR COMPLETAR: confirmar] |
| **Video final** | Entregarte el video | Ejecución del contrato | **21 días** desde su creación [POR COMPLETAR: confirmar 14-30] |
| **Muestra de voz y sus derivados (embedding)** | Sintetizar la narración con tu voz | **Consentimiento explícito** (RGPD art. 6.1.a y, cuando se considere biométrico, 9.2.a); consentimiento expreso (México) | **180 días tras el último uso** (aviso a los 150) o antes si la borras |
| Atestación de voz por cada muestra (versión y huella del texto, fecha, declaraciones) y huella (hash) de la muestra | Acreditar tu declaración de derechos o permiso sobre la voz | Obligación de acreditarlo / interés legítimo | La declaración queda en el registro de aceptaciones (arriba); la muestra y derivados, según la política de voz |
| **Bloqueo de re-registro**: código irreversible (HMAC con clave secreta) del correo de una cuenta cerrada por ser de un menor o por reincidencia; no contiene el correo | Impedir que el mismo correo vuelva a registrarse tras una baja por menor de edad o reincidencia | Interés legítimo (seguridad y protección de menores) | **24 meses** [POR COMPLETAR: confirmar con abogado] |
| **Huella de muestras de voz dadas de baja** (SHA-256 del archivo, sin audio ni embedding) tras una denuncia que procede | Rechazar que se vuelva a subir exactamente la misma muestra | Interés legítimo (prevención de abuso) | **24 meses** [POR COMPLETAR: confirmar con abogado] |
| Registros técnicos del servidor y de la aplicación | Seguridad, diagnóstico, abuso | Interés legítimo | Logs de la aplicación 14-30 días (sin correo, solo identificador interno); logs del proxy hasta 14 días y anonimizados |
| Registro de acciones de administración (sin datos personales) | Seguridad y rendición de cuentas | Interés legítimo | 12 meses |
| Denuncias que envíes (si las envías), con tu contacto si quieres respuesta, y **contranotificaciones** del usuario cuya voz se bloquea | Atender abusos y derechos de autor | Interés legítimo / obligación legal | Contacto y descripción al cerrar el caso; contranotificación 90 días tras el cierre; registro mínimo [POR COMPLETAR: p. ej. 12 meses] |
| Correo que escribes al soporte | Atender tu solicitud | Interés legítimo / contrato | [POR COMPLETAR] |

**No** realizamos decisiones automatizadas con efectos jurídicos sobre ti. La generación de contenido con IA es el propio Servicio; las decisiones de moderación (p. ej. rechazar un guion) pueden ser automáticas y puedes pedir revisión humana.

## 4. Datos que NO tratamos

Dirección IP persistente, huella de dispositivo, ubicación, teléfono, nombre real, fecha de nacimiento, documentos de identidad, publicidad ni analítica de terceros. Las limitaciones de tasa y bloqueos por abuso usan datos en memoria que no se conservan. (Detalle técnico: documento 05 §10.)

## 5. Tu voz: dato sensible

- La muestra de voz puede considerarse un **dato biométrico** si se usa para identificar a una persona. **No la usamos para identificarte**, sino para sintetizar audio. Aun así, la tratamos con las garantías de un dato sensible.
- Solo la usa tu cuenta; **el equipo de administración no puede escucharla ni descargarla**, solo ver metadatos y bloquearla, restablecerla o borrarla ante abuso.
- Cifrada en reposo **con una clave propia por archivo**: al borrarla destruimos la clave, y las copias de seguridad también quedan ilegibles. Con permisos restringidos y copia de seguridad cifrada.
- Si se denuncia tu voz, la **bloqueamos de inmediato**; si la denuncia procede, borramos el embedding y la caché en 24 horas y la muestra en 7 días, y conservamos solo la huella (SHA-256) de la muestra 24 meses. Las 2 voces **incluidas** del servicio son sintéticas, no son datos personales y no se borran con tu cuenta.
- **Revocación:** al borrar tu voz se eliminan la muestra, los derivados y el registro de uso; los videos ya generados se conservan hasta que expiren o los borres, salvo que nos pidas borrarlos.
- No se usa para entrenar ni afinar modelos ni se entrega a terceros.
- Más detalle: Política de Voz Clonada y Consentimiento.

## 6. Con quién compartimos datos

No vendemos datos. Podemos usar **encargados del tratamiento**, bajo contrato:

| Encargado | Qué hace | Datos que ve | País | Garantías |
|---|---|---|---|---|
| **[POR COMPLETAR: proveedor de servidor/VPS]** | Alojamiento | Todo lo almacenado (cifrado en disco) | [POR COMPLETAR] | [POR COMPLETAR: acuerdo de tratamiento] |
| **[POR COMPLETAR: proveedor SMTP]** | Envío de correos de verificación y avisos | Tu correo y el contenido del mensaje | [POR COMPLETAR] | Retención corta [POR COMPLETAR] |
| **[POR COMPLETAR: proveedor de copias de seguridad fuera del servidor, si lo hay]** | Copias cifradas | Datos cifrados | [POR COMPLETAR] | Cifrado del lado del cliente |
| **[POR COMPLETAR: si hay workers de terceros]** | Procesamiento de IA | [POR COMPLETAR: la muestra de voz no debería salir del servidor] | [POR COMPLETAR] | [POR COMPLETAR] |

También podemos revelar datos cuando una ley o autoridad competente lo exija, o para proteger derechos, seguridad o evitar un daño grave, con la mínima información necesaria.

## 7. Transferencias internacionales

Si los datos salen de tu país o del EEE (p. ej. por el proveedor de alojamiento o de correo), usamos garantías adecuadas (decisión de adecuación, cláusulas contractuales tipo u otro mecanismo) **[POR COMPLETAR: según proveedores y país]**.

## 8. Plazos de conservación

Resumen de la columna "Cuándo se borran" de la sección 3, más:

- Cuenta eliminada: **7 días de gracia** (puedes cancelar con el enlace del correo o pedir borrado inmediato). Pasados esos días eliminamos tus proyectos, videos, voces, sesiones y credenciales.
- **Copias de seguridad:** los datos borrados pueden permanecer en copias cifradas hasta **35 días** antes de rotar; si restauramos una copia, volvemos a aplicar los borrados pendientes antes de reabrir el servicio.
- Registro de borrado (sin correo ni usuario): 60 días.
- **Bloqueo de re-registro y huellas de voz:** 24 meses (sección 3); sobreviven al borrado de cuenta porque su finalidad es impedir el re-registro o la resubida, y no contienen tu correo ni audio.
- Datos que mantenemos tras el borrado de cuenta: el registro de administración sin datos personales (12 meses), los logs técnicos (14-30 días), pseudonimizados, y el **registro de aceptaciones** (versiones, huellas y fechas, sin tu correo ni tu nombre de usuario) durante [5] años como prueba para reclamaciones.

## 9. Tus derechos

Según tu ley (RGPD, LFPDPPP "ARCO" y otras): **acceso, rectificación, cancelación/supresión, oposición, limitación, portabilidad, retirada del consentimiento** y a no ser objeto de decisiones automatizadas con efectos significativos.

- **Desde la aplicación:** "Cuenta" permite descargar tus datos (ZIP con correo, usuario, preferencias, proyectos y videos vigentes), cambiar el correo, cerrar sesiones, borrar tu voz y borrar tu cuenta.
- **Por correo:** **[POR COMPLETAR: correo de derechos]** (ARCO / GDPR). Responderemos en **[POR COMPLETAR: p. ej. 30 días / plazo de la ley local]**. El ejercicio es **gratuito**, salvo costos razonables de reproducción o envío cuando la ley lo permita.
- Podemos pedirte confirmar tu identidad desde el correo de la cuenta.
- **Reclamaciones:** puedes acudir a la autoridad de protección de datos de tu país **[POR COMPLETAR: p. ej. la Secretaría competente en México; AEPD en España; autoridad de tu Estado miembro en la UE]**.

## 10. Menores

Ferimenty no está dirigido a menores de 18 años y no recopilamos a sabiendas datos de menores. Si crees que un menor se registró, escribe a **[POR COMPLETAR: correo]**; **suspenderemos la cuenta de inmediato**, la verificaremos en un máximo de 72 horas y eliminaremos la cuenta y sus datos sin periodo de gracia; conservaremos solo un código irreversible del correo para impedir un nuevo registro (24 meses).

## 11. Seguridad

Contraseñas con Argon2id, sesiones revocables, doble verificación por correo en cada sesión nueva, cifrado de disco y de copias de seguridad, aislamiento del procesamiento de audio y render, acceso mínimo del personal y registros sin datos sensibles. Ningún sistema es infalible. Si hay una brecha que te afecte, notificaremos a la autoridad y a ti conforme a la ley (por ejemplo, en 72 horas a la autoridad bajo el RGPD).

## 12. Cookies

Ver la Política de Cookies. Usamos solo una cookie de sesión esencial.

## 13. Cambios

Se aplica la sección "Cambios a los documentos" de los Términos (14). Cuando cambie esta política te avisamos por correo y en la aplicación con [15] días (menores) o [30] (sustanciales). Si el cambio afecta a **tu voz, a nuevos usos de tus datos o a tus derechos**, te pediremos que lo aceptes con un clic (no basta seguir usando el Servicio) y, si el tratamiento se basa en tu consentimiento, volveremos a pedirlo. Guardamos la versión y la huella del texto que aceptas (sin IP). Antes de la entrada en vigor puedes exportar tus datos y cerrar tu cuenta.

## 14. Contacto

**[POR COMPLETAR: nombre del responsable, domicilio, correo de privacidad]**

---

### Notas para el abogado (eliminar al publicar)

1. Confirmar si la muestra o el embedding de voz es "dato biométrico" o "sensible" en cada jurisdicción objetivo (RGPD art. 9, BIPA/Texas CUBI, LFPDPPP, etc.) y si hace falta una DPIA.
2. Verificar bases jurídicas, plazos de respuesta y autoridad en México (nueva LFPDPPP, 2025) y en los países objetivo.
3. Decidir si se publica un aviso simplificado y uno integral (México).
4. "Sin IP" (05 §10) es decisión vigente: valorar si la evidencia de aceptación y la atestación de voz sin IP bastan; alternativa: `ip_hash` con sal rotatoria (05 §3.21). Confirmar el plazo de [5] años tras el cierre del registro de aceptaciones y su base jurídica.
5. Confirmar los plazos propuestos (video 21 días, voz 180, proyectos 18 meses).
6. Validar la política de cambios (sección 13 y Términos 14): aviso de 15/30 días, reaceptación con clic para cambios sustanciales o que afecten voz, datos o derechos. Ver `docs/09` §14.
