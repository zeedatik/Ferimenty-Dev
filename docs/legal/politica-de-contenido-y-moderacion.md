# Política de Contenido y Moderación de Ferimenty

> **BORRADOR. Debe revisarlo un abogado antes de publicarse. No es asesoría legal.** `[POR COMPLETAR]` marca datos faltantes. Cubre moderación, denuncias, retirada de contenido, DMCA y revisión de decisiones. Marco: 06 PER-05 (procedimiento de denuncias), 06 VOZ-04, 05 §9.3 (el admin no ve contenido sin auditoría).

**Versión:** [POR COMPLETAR] · **Última actualización:** [POR COMPLETAR]
Titular: **[POR COMPLETAR]**

## 1. Principios

1. Tu contenido es **privado por defecto**: en la versión actual Ferimenty no tiene galería pública ni compartición; descargas tus Resultados y los publicas tú donde quieras.
2. **No revisamos de forma rutinaria** lo que creas. Aplicamos filtros automáticos y actuamos ante denuncias, riesgos graves u órdenes legales.
3. Actuamos de forma **proporcionada**, con registro mínimo y sin guardar contenido en los logs.

## 2. Contenido que no se permite

Ver la Política de Uso Aceptable. Prioridades de actuación (de mayor a menor gravedad):

1. Contenido sexual con menores (tolerancia cero).
2. Suplantación de voz o identidad para fraude, extorsión o engaño; deepfakes íntimos.
3. Violencia, terrorismo, odio, acoso y autolesión.
4. Infracción de derechos de autor, marca, imagen o voz.
5. Abuso técnico (inyección de código, evasión de cuotas).

## 3. Cómo moderamos

### 3.1 Filtros automáticos [POR COMPLETAR: confirmar implementación]

- **Entrada:** la idea y el texto del proyecto se revisan antes de generar el guion.
- **Salida:** el guion aprobado se revisa antes de sintetizar la voz y de renderizar.
- Si el filtro bloquea un trabajo, ves un mensaje con un código de motivo; puedes reformular o pedir revisión humana.
- Los filtros pueden equivocarse. No guardamos el texto bloqueado en los logs; solo el código de motivo y el identificador interno.

### 3.2 Revisión humana

- Solo ante una **denuncia**, una **alerta de seguridad** o una **orden legal**.
- El acceso queda **auditado** (quién, cuándo, por qué) y se limita al mínimo necesario. El equipo **no puede escuchar ni descargar muestras de voz**; ve metadatos y puede bloquear, restablecer o borrar.
- Los administradores acceden al contenido solo con un motivo registrado (`proyecto_ver` con motivo, 05 §9.3).

### 3.3 Medidas

| Medida | Cuándo |
|---|---|
| Rechazar un trabajo o pedir reformular | Infracción leve o ambigua |
| Retirar el video o el proyecto | Infracción confirmada |
| Bloquear (de forma automática e inmediata), restablecer o borrar una voz; retener los videos hechos con ella | Denuncia de voz sin autorización; sospecha de suplantación (ver sección 4 y Política de Voz §7) |
| Limitar cuotas | Abuso técnico |
| Suspender la cuenta | Infracción grave o reiterada; sospecha de menor (suspensión inmediata y verificación en un máximo de 72 h) |
| Cerrar y borrar la cuenta, y bloquear el correo para nuevos registros | Reincidencia, contenido ilegal grave, menor de edad (borrado inmediato tras la verificación) |
| Notificar a las autoridades | Contenido sexual con menores, amenazas graves, requerimiento legal [POR COMPLETAR: autoridad y procedimiento, p. ej. NCMEC si hay usuarios de EE. UU.] |

## 4. Cómo denunciar

Canal: **[POR COMPLETAR: formulario `/reportar` y correo de denuncias]**. Indica: qué contenido, por qué infringe, tu relación (titular de la voz, de los derechos, tercero) y un contacto si quieres respuesta. Puedes denunciar de forma anónima si el canal lo permite **[POR COMPLETAR]**; así tardaremos más o no podremos pedirte más datos.

**Tiempos objetivo [POR COMPLETAR: validar con capacidad real]:**

| Tipo | Primera respuesta | Medida preventiva |
|---|---|---|
| Contenido sexual con menores | Inmediata | Inmediata |
| Menor (cuenta) | Inmediata | Suspensión inmediata de la cuenta; verificación humana en un máximo de 72 h |
| Voz sin autorización / suplantación | Acuse inmediato; revisión humana en 24 h (tope 72 h) | **Bloqueo automático e inmediato de la voz**; contranotificación posible (ver 4.1) |
| Derechos de autor | 5 días hábiles | Retirada tras aviso válido |
| Otros | 7 días | Según gravedad |

Guardamos un **registro mínimo** de la denuncia (tipo, fecha, resolución) por **[POR COMPLETAR: p. ej. 12 meses]**; el correo del denunciante solo si desea respuesta y se borra con el cierre. Si dejas contacto puedes consultar el estado del caso con un enlace personal (no se te dan datos del usuario denunciado). No se castiga la denuncia errónea hecha de buena fe, pero las denuncias falsas reiteradas con mala fe pueden limitar tu acceso al formulario (el correo sigue abierto).

### 4.1 Contranotificación (usuario cuya voz o contenido fue bloqueado)

Si bloqueamos tu voz por una denuncia, te avisamos y puedes presentar una **contranotificación** en **10 días corridos** (hasta 1500 caracteres; declaras que la voz es tuya o que tienes autorización escrita de su titular mayor de edad; no se adjuntan audios ni documentos de identidad). Es un dato personal: lo borramos 90 días después del cierre del caso y no se comparte con el denunciante salvo que la ley lo exija **[POR COMPLETAR: abogado]**. **No restablece nada por sí sola**: una persona decide en un máximo de 10 días hábiles. Si no respondes, se resuelve a favor de la denuncia. Sigue el mismo patrón que el contra-aviso de la sección 5.3.

## 5. Derechos de autor: aviso y retirada (DMCA y equivalentes)

**Agente designado de derechos de autor:** **[POR COMPLETAR: nombre, domicilio, correo, teléfono]** (debe registrarse ante la Oficina de Copyright de EE. UU. y renovarse cada 3 años [POR COMPLETAR: confirmar]).

### 5.1 Aviso de infracción

Debe incluir: (1) identificación de la obra protegida; (2) identificación del material y su ubicación suficiente para localizarlo; (3) tus datos de contacto; (4) declaración de buena fe de que el uso no está autorizado; (5) declaración, bajo pena de perjurio, de que la información es exacta y de que eres el titular o estás autorizado; (6) firma física o electrónica. Un aviso incompleto puede no tramitarse.

### 5.2 Qué hacemos

Retiramos o bloqueamos el material de forma expedita, avisamos al usuario y le ofrecemos presentar un contra-aviso.

### 5.3 Contra-aviso

El usuario puede responder con: identificación del material retirado, declaración bajo pena de perjurio de que fue retirado por error o identificación errónea, consentimiento a la jurisdicción de un tribunal competente y su firma. Si el denunciante no acredita una demanda judicial en el plazo legal, restablecemos el material (10-14 días hábiles [S]).

### 5.4 Infractores reincidentes

Cerramos las cuentas con **[POR COMPLETAR: p. ej. 3]** avisos válidos de derechos de autor. Para **denuncias de voz** que proceden se aplican **strikes** (por cada caso resuelto a favor del denunciante; caducan a los 12 meses del cierre): el 1.º, voz borrada y aviso formal; el 2.º en 12 meses, voz borrada y **sin poder subir voces durante 90 días**; el 3.º en 12 meses, o 1 solo por un motivo grave (deepfake íntimo, fraude, suplantación con daño, menor), **cierre de la cuenta y bloqueo del correo** para nuevos registros (se guarda solo un código irreversible, el HMAC del correo, 24 meses **[POR COMPLETAR: abogado]**). Si cierras tu cuenta, los strikes se pierden; por eso se bloquea el correo en los cierres por reincidencia.

### 5.5 Avisos falsos

Quien envíe un aviso o contra-aviso falso puede responder legalmente.

### 5.6 Fuera de EE. UU.

Usamos el mismo canal para avisos conforme a la normativa local aplicable (p. ej. mecanismo de notificación y acción del Reglamento de Servicios Digitales en la UE) **[POR COMPLETAR: confirmar con abogado qué aplica]**.

## 6. Derechos de imagen, voz e intimidad

La retirada por violación de voz, imagen o intimidad no sigue el procedimiento DMCA sino esta política. Aceptaremos denuncias del titular, de su representante legal o apoderado y de terceros que vean un abuso, con prueba razonable de identidad (sin pedirte más datos de los necesarios).

Cuando la denuncia es de **voz clonada sin autorización o suplantación**, **bloqueamos la voz de inmediato y de forma automática** (Política de Voz, sección 7) y la mantenemos bloqueada hasta que una persona decida; el usuario puede presentar una contranotificación (4.1), y si la denuncia procede o no acredita la autorización la voz se borra y se retiran los videos asociados. La declaración (atestación) que el usuario aceptó al subir la voz **no nos exime** de actuar sobre la denuncia.

## 7. Revisión de decisiones

Si crees que cometimos un error al bloquear contenido o suspender tu cuenta, escribe a **[POR COMPLETAR: correo]** en **[POR COMPLETAR: p. ej. 30 días]**. Un miembro del equipo distinto del que decidió revisará el caso y responderá en **[POR COMPLETAR: p. ej. 15 días]**. Las medidas de seguridad urgentes pueden mantenerse mientras tanto.

## 8. Transparencia

**[POR COMPLETAR: si se publicará un informe periódico de denuncias y acciones.]** Los avisos de Ferimenty a usuarios sobre cambios aparecen en `/app/anuncios` y por correo.

## 9. Protección de datos en la moderación

Los registros de moderación usan identificadores internos y códigos de motivo, no correo, y no guardan el contenido. Los casos de menores pueden dejar, además, el código irreversible del correo bloqueado (sección 5.4 y Política de Privacidad). Los datos de la denuncia se tratan según la Política de Privacidad.

## 10. Contacto

**[POR COMPLETAR: correo de moderación, de derechos de autor y de privacidad]**
