# 09 - Menores, marco legal y términos de Ferimenty

> **Aviso: esto es documentación de investigación, NO es asesoría legal.** Resume cómo otras plataformas tratan a los menores y qué normas podrían aplicar. Las fuentes son mayormente secundarias (prensa, despachos, blogs de cumplimiento); varias se contradicen o pueden estar desactualizadas. Todo lo que aquí se afirma debe ser revisado por un abogado con ejercicio en la(s) jurisdicción(es) del titular y de los usuarios antes de publicar cualquier término o política.
> Fecha de la investigación: 17 de noviembre de 2026. Marcas: **[V]** verificado en al menos una fuente que parece primaria o consistente; **[S]** solo fuentes secundarias o en conflicto; **[C]** conocimiento previo sin verificar en esta investigación; **[J]** depende de la jurisdicción.
> Alcance: solo documentación. Las inconsistencias detectadas están en §12. Actualización 2026-11-17 (decisiones del dueño): casilla 18+ confirmada, atestación de voz en cada subida (§8), registro de aceptaciones (§14) y política de cambios a los documentos (§14.2-14.5); el diseño técnico está en 04 §6.2, 05 §3.20-3.22 y 06 §4.20 (ACE) y VOZ-01, VOZ-08..12. Los borradores de textos legales están en `docs/legal/`.

---

## 1. Resumen ejecutivo

1. **Recomendación para el MVP: servicio solo para mayores de edad (18+, o la mayoría de edad local si es mayor), con declaración de edad en el registro, bloqueo si no se declara, y política de baja inmediata si se detecta un menor.** No se guarda fecha de nacimiento. Detalle en §5 y §6.
2. Razón principal: Ferimenty combina tres factores que, juntos, hacen costoso admitir menores: (a) **clona voces** (la muestra es un dato biométrico potencial; COPPA ya incluye *voiceprints* como identificador biométrico [V]), (b) genera **contenido con IA** de personas (riesgo de suplantación y de contenido sexual con menores) y (c) su diseño de datos es deliberadamente mínimo (solo correo y usuario) y no tiene infraestructura de verificación parental.
3. Las plataformas grandes estandarizaron en 13+ con consentimiento parental o cuentas supervisadas, y en 2025-2026 están moviéndose a **estimación de edad por IA / verificación facial o con documento** (Roblox, Discord, YouTube, OpenAI) [V]. Esa maquinaria requiere proveedores terceros (p. ej. Persona) y datos que Ferimenty prometió no tener. Para un equipo de 1-3 personas no es viable en el MVP.
4. La autodeclaración **no es una protección jurídica completa** (la Comisión Europea la considera insuficiente cuando el riesgo es alto [V, DSA guidelines]; Brasil la descarta para contenido impropio de menores [S]). Se reduce el riesgo con: sin marketing dirigido a menores, tono y diseño de adultos, baja inmediata ante indicios y registro de la declaración. Se escalaría a verificación real si aparece señal de uso por menores (disparador en §6.6, coincide con DAT-10 de 06).
5. **Evidencia de aceptación y cambios (nuevo, §14):** cada documento mostrado se registra con versión, hash SHA-256 del texto, fecha UTC, idioma y acción (sin IP). Los cambios futuros: la propuesta del dueño (correo y aceptación tácita tras unas horas de uso) **no es segura** para cambios importantes; se recomienda aviso de 15-30 días y reaceptación por clic en los cambios sustanciales o que toquen voz, datos o derechos (§14.2-14.4).
6. Obligaciones que aplican aunque sean solo adultos: transparencia de contenido sintético (AI Act art. 50 [S]), consentimiento de la persona clonada, aviso de privacidad / política, ARCO/GDPR, mecanismo de aviso y retirada (DMCA, DSA art. 16 si aplica), propiedad intelectual y licencias de modelos.
7. Bloqueantes de licencia antes de producción: **TwIL-8B es no comercial** (solo uso del dueño) y la **licencia de los pesos de Pocket TTS está en conflicto** (CC BY 4.0 vs MIT) además de una condición de uso de la clonación (sin consentimiento, no) [S]. Los términos no pueden prometer derechos comerciales sobre una salida si se generó con un modelo no comercial.

---

## 2. Cómo manejan a los menores otras plataformas

> Datos al 17-nov-2026 según las fuentes enlazadas. La mayoría de las páginas oficiales no se leyeron directamente (la búsqueda devuelve resúmenes); los puntos marcados **[S]** deben contrastarse con la página oficial antes de citarlos.

### 2.1 Tabla comparativa

| Plataforma | Edad mínima | Consentimiento parental | Verificación de edad | Cuentas supervisadas / restringidas | Funciones restringidas a menores | Datos |
|---|---|---|---|---|---|---|
| **Roblox** | Sin edad mínima fija para jugar [C]; chat por tramos | Chat desactivado por defecto para menores de 9, salvo consentimiento parental tras verificar edad [V]; controles parentales para corregir edad [V] | Desde enero 2026, verificación de edad **obligatoria para usar el chat**, a nivel mundial: estimación facial (proveedor Persona) o documento para 13+; imágenes y video se eliminan tras procesar [V] | Controles parentales; tramos de edad (menos de 9, 9-12, 13-15, 16-17, 18-20, 21+) y chat solo con tramos cercanos [S]; niveles "Kids/Select" anunciados para 2026 [S, una sola fuente] | Chat, y funciones sociales, condicionadas a la verificación [V] | Biométrico efímero a cargo de un tercero; críticas por fiabilidad en los bordes de edad y por cuentas verificadas revendidas [S] |
| **Fortnite / Epic Games** | 13 años o la edad de consentimiento digital del país si es mayor [V] | Menores de esa edad obtienen una **Cabined Account**: se pide el correo de un padre/tutor, que debe aprobar funciones; compras y chat de voz/texto, apagados hasta aprobar [V/S] | Autodeclaración de fecha de nacimiento; sin documento obligatorio [S] | Cabined Account: se puede jugar, pero sin chat ni compras hasta consentimiento; termina al cumplir 13 (o la edad local) [V] | Chat, compras, ciertas funciones sociales [S] | Tras la sanción de la FTC (2022: 520 millones de dólares en total, incluidos 275 por recopilar datos de menores de 13 sin consentimiento parental) [V] el diseño parte de COPPA |
| **Discord** | 13 [C; no confirmado en esta búsqueda] | No hay consentimiento parental formal; app "Family Center" opcional [C] | Anunciado en feb-2026 el modelo **"teen-by-default"**: todos tratados como adolescentes salvo que prueben ser adultos con estimación facial o documento; modelo de inferencia de edad para que la mayoría de adultos no vea la solicitud [V]. El despliegue global se retrasó (fuentes en conflicto sobre fechas) [S] | Experiencia adolescente por defecto: filtros de contenido, espacios con restricción de edad, bandeja de solicitudes de mensajes, alertas de amistad [V] | Contenido para adultos y espacios con restricción de edad sin verificación [V] | Verificación vía proveedores; polémica por privacidad y retraso por críticas [S] |
| **TikTok** | 13 (formulario de fecha de nacimiento completa) [V] | Family Pairing opcional para vincular cuenta de padre y de adolescente (13+) [S] | Autodeclaración; búsqueda y retirada de cuentas sospechosas de menores de 13; **nuevo sistema de detección de edad en la UE (ene-2026)** [V/S]. No pide documento [S] | Mensajes directos desactivados para menores de 16; límites a descargas de contenido de menores de 16 [S] | DM, descargas, tiempo en pantalla, modo restringido [S] | Detección interna; el Parlamento Europeo aprobó una resolución **no vinculante** pidiendo edad mínima 16 con consentimiento parental entre 13 y 16 [S] |
| **YouTube / Google** | 13 para cuenta propia; menores de 13 mediante **experiencia supervisada (Family Link)** [V/C] | Los padres gestionan la cuenta supervisada; para adolescentes 13-17, supervisión **voluntaria** [V] | **Estimación de edad con aprendizaje automático** (señales de búsqueda, categorías de video, antigüedad de cuenta) para inferir si es menor de 18, con independencia de la fecha declarada; pruebas en EE. UU. y despliegue global previsto en 2026 [V] | Protecciones de adolescente automáticas si se estima menor de 18 [V] | Anuncios personalizados, contenido sensible, funciones de comentarios y subida [S] | Señales de uso (no biometría) [V] |
| **ChatGPT / OpenAI** | 13 o la edad mínima del país; menores de 18 necesitan permiso de padre/tutor según los términos de dic-2024 [V, copia archivada]; la variante para el EEE sería **16** [S] | Permiso en los términos; controles parentales que vinculan cuentas (horas de silencio, desactivar voz, memoria y generación de imágenes; los padres no leen las conversaciones) [V/S] | **Predicción de edad** para estimar menor de 18; si se estima o se declara 13-17, se activa "ChatGPT for Teens"; verificación con selfie/documento mediante Persona para corregir errores [V] | "ChatGPT for Teens": restringe violencia gráfica, juego de rol sexual/romántico, autolesiones [V] | Voz, memoria, generación de imágenes (activables por los padres) [V] | Persona procesa la verificación; OpenAI no repite la predicción tras verificar [V] |
| **Servicios de clonación de voz / TTS** | No investigado en esta ronda. Pendiente revisar términos de proveedores comerciales de clonación de voz (edad mínima y exigencias de consentimiento) | | | | | |

### 2.2 Patrones comunes

1. **13 años es el estándar de facto** porque COPPA (EE. UU.) hace costoso admitir menores de 13 sin consentimiento parental verificable. En la UE y países hispanos la edad de consentimiento digital varía (§3.2).
2. **Dos estrategias para los menores de la edad umbral:** (a) bloquearlos, o (b) admitirlos con cuenta **acotada** y consentimiento del padre (Epic, YouTube Family Link, Roblox).
3. **La verificación evoluciona de autodeclaración a estimación/verificación asistida** y delega en terceros (Persona y similares). Hay críticas de privacidad (datos biométricos) y de fiabilidad.
4. **Las funciones de riesgo se restringen, no el servicio entero**: chat, voz, compras, mensajes directos, generación de imágenes.
5. **Ninguna plataforma "pide pocos datos y a la vez verifica la edad"**: la verificación casi siempre implica dato adicional (selfie, documento, señales de comportamiento). Para Ferimenty esto choca con el principio 0.1 de 05.

### 2.3 Fuentes de §2

- Roblox: [Roblox exige verificación de edad en todo el mundo para chat (IR)](https://ir.roblox.com/news/news-details/2026/Roblox-Requires-Users-Worldwide-to-Age-Check-to-Access-Chat/default.aspx), [Roblox Newsroom (nov-2025)](https://about.roblox.com/newsroom/2025/11/roblox-requires-age-checks-limits-minor-and-adult-chat), [Biometric Update (ene-2026)](https://www.biometricupdate.com/202601/roblox-rolls-out-facial-age-estimation-for-chat-access-globally).
- Epic/Fortnite: [Cabined Account (wiki de la comunidad)](https://fortnite.fandom.com/wiki/Cabined_Account), [Dork: explicación](https://readdork.com/gaming/fortnite-cabined-account-parental-consent-explained-357c99a0cc). Contrastar con el portal de controles parentales de Epic y con la nota de la FTC (2022).
- Discord: [TechCrunch (feb-2026)](https://techcrunch.com/2026/02/09/discord-to-roll-out-age-verification-next-month-for-full-access-to-its-platform/), [Help Net Security](https://www.helpnetsecurity.com/2026/02/10/discord-age-verification-settings/), [Bitdefender (retraso)](https://www.bitdefender.com/en-us/blog/hotforsecurity/discord-delays-age-verification-2026).
- TikTok: [Age Appropriate Experiences (oficial)](https://www.tiktok.com/legal/page/global/age-appropriate-experiences/en), [Eunews (ene-2026)](https://www.eunews.it/en/2026/01/16/tiktok-new-mechanism-to-restrict-social-media-use-by-under-18s/).
- YouTube: [Understanding age estimation on YouTube (ayuda)](https://support.google.com/youtube/answer/16422785?hl=en), [YouTube Blog: protecciones para más adolescentes](https://blog.youtube/news-and-events/extending-our-built-in-protections-to-more-teens-on-youtube/), [Consejos para padres de adolescentes](https://support.google.com/youtube/answer/2802272).
- OpenAI: [ChatGPT for Teens (ayuda)](https://help.openai.com/en/articles/20001421-chatgpt-for-teens), [Introducing parental controls](https://openai.com/index/introducing-parental-controls/), [Terms of Use (dic-2024, copia)](https://open.windriver.com/info/uni-license-list/licenses/openai-tou-20241211.html).

---

## 3. Marco legal aplicable a un servicio que clona voces y genera contenido con IA

> Ferimenty, siendo una web abierta, puede quedar bajo varias leyes a la vez según **dónde estén los usuarios** (no solo dónde esté el titular). Con usuarios internacionales, el enfoque práctico es cumplir la regla más estricta razonable (GDPR + COPPA como piso) y marcar lo local.

### 3.1 Estados Unidos

| Norma | Qué dice (resumen) | Efecto en Ferimenty |
|---|---|---|
| **COPPA** (FTC) | Aplica a servicios dirigidos a menores de 13 o con **conocimiento real** de que un usuario lo es: exige aviso y consentimiento parental verificable. La enmienda de 2025 amplió "información personal" a **identificadores biométricos, incluidas huellas de voz**; entró en vigor el 23-jun-2025 y el plazo de cumplimiento general fue el **22-abr-2026** [V/S]. Una declaración de política de la FTC (25-feb-2026) limita la aplicación cuando los datos del menor se recogen solo para verificar edad [S]. | Si se admiten menores de 13, la muestra de voz sería información personal sensible bajo COPPA. Con "solo adultos" el riesgo se reduce, pero **conocimiento real** (p. ej. un padre avisa o el usuario escribe su edad en un guion) obliga a borrar. Por eso hay baja inmediata (§6.5). |
| Leyes de biometría estatales (**Illinois BIPA**, **Texas CUBI**, Washington) | *Voiceprints* como biométrico; Illinois exige aviso y consentimiento escrito, política de retención y permite demandas privadas con daños de 1 000 / 5 000 dólares por infracción; Texas exige aviso y consentimiento para fines comerciales y lo hace cumplir el fiscal general [S]. | El **embedding de voz** (05 §3.10) puede considerarse *voiceprint* si se usa para identificar. Mitigaciones: consentimiento escrito específico (ya existe en 05), política de retención y destrucción publicada (180 días), no usar el embedding para identificar. Evaluar con abogado si se bloquean estados con BIPA hasta tener asesoría. |
| **Derecho a la propia imagen / voz** (ELVIS Act de Tennessee, Cal. Civil Code 3344 y AB 2602/1836, leyes de réplica digital de Nueva York e Illinois) | Prohíben usar la voz de una persona sin consentimiento, algunas alcanzan a **quien distribuye la herramienta** [S]. | Refuerza que la plataforma exija consentimiento y tenga denuncia y baja rápida. |
| **NO FAKES Act** (federal) | Propuesta de derecho federal sobre voz e imagen y sistema de retirada; **no es ley** a la fecha de las fuentes; estado en comité (fuentes en conflicto) [S]. | Vigilar. |
| **TAKE IT DOWN Act** (2025) | Penaliza imágenes íntimas no consentidas, incluidas las generadas por IA, y obliga a plataformas a retirar a petición en 48 h [C; no confirmado en esta búsqueda]. | Retirada rápida y prohibición de contenido sexual con personas reales (§9). |
| **DMCA §512** | Puerto seguro para alojar contenido de usuarios si se registra un **agente designado** ante la Oficina de Copyright (renovación cada 3 años), se tiene política de infractores reincidentes y se atienden avisos y contra-avisos [V]. | Necesario si hay usuarios o titulares de derechos de EE. UU. (§10). |
| **FCC** (llamadas con voz de IA) | Las llamadas automáticas con voz de IA requieren consentimiento previo [S]. | Ferimenty no llama; prohibir en la política de uso la clonación para robocalls o fraude. |

### 3.2 Unión Europea y Reino Unido

| Norma | Qué dice (resumen) | Efecto |
|---|---|---|
| **RGPD art. 8** (servicios de la sociedad de la información dirigidos directamente a niños) | Consentimiento de datos válido desde los **16**; los Estados pueden bajarlo hasta **13** [V]. Por país (las fuentes difieren; **verificar en cada ley nacional**): **13**: Bélgica, Dinamarca (discrepancia: 13 o 15), Estonia, Finlandia, Letonia, Malta, Portugal, Suecia, Reino Unido; **14**: Austria, Bulgaria, Chipre, Italia, Lituania, **España**; **15**: Chequia (discrepancia), Francia, Grecia, Eslovenia; **16**: Alemania, Croacia, Hungría, Irlanda, Luxemburgo, Países Bajos, Polonia, Rumanía, Eslovaquia [S]. España tiene un **proyecto de ley orgánica** para subirla de 14 a 16; sin confirmar su aprobación [S]. | Otra razón para el 18+: evita tener que mantener una tabla de 27 países. |
| **RGPD art. 9** (categoría especial) | La voz es dato biométrico inherente según el EDPB, pero pasa a categoría especial cuando se procesa para **identificar de forma única** a alguien; entonces se necesita consentimiento explícito [S]. | Tratar la muestra como dato sensible (ya en 06 VOZ-07). Documentar que el embedding **no se usa para identificar** sino para sintetizar; aun así se pide consentimiento explícito. Preparar una evaluación de impacto (DPIA) breve. |
| **RGPD arts. 12-22** | Información clara, acceso, rectificación, supresión, limitación, portabilidad, oposición; respuesta en 1 mes. | Cubierto en 05 §9.2 (exportación, borrado) y en la política de privacidad. |
| **RGPD arts. 33-34** | Notificar brechas a la autoridad en 72 h. | 06 §9 y DAT-07. |
| **Ley de Servicios Digitales (DSA) art. 28** y **Directrices del 14-jul-2025** | Las **plataformas en línea** deben garantizar un alto nivel de privacidad, seguridad y protección de menores; las directrices (no vinculantes) dicen que la autodeclaración no es garantía adecuada cuando el riesgo es alto y recomiendan estimación o verificación de edad; no se obliga a tratar datos adicionales para detectar menores [V]. | Una "plataforma en línea" almacena **y difunde al público** contenido de usuarios. Con el MVP **privado** (descarga personal, sin galería) Ferimenty sería un servicio de alojamiento, no una plataforma en línea, por lo que art. 28 probablemente no aplica **[J, confirmar con abogado]**. Si se añade galería pública o compartir, reevaluar. El art. 16 (mecanismo de notificación) sí aplica a alojamiento. |
| **Reglamento de IA (AI Act) art. 50** | Transparencia: los **proveedores** de sistemas que generan audio, imagen o video sintético deben **marcar las salidas en formato legible por máquina**; quien despliega un deepfake debe **revelar** que es artificial. Aplica desde el **2-ago-2026**; el paquete "Digital Omnibus" solo dio un plazo de gracia hasta el **2-dic-2026** a sistemas ya en el mercado antes de esa fecha para el marcado técnico [S]. Directrices finales de la Comisión del 20-jul-2026 [S]. | Ferimenty sería **proveedor** (genera audio/video) y el usuario el **desplegador**. Como el MVP sale después de la fecha de gracia, hay que incluir **marcado técnico** (metadatos y marca de agua cuando sea viable) y **aviso visible**. Esto adelanta la "marca de agua técnica" que 06 dejaba en fase Post (VOZ-04). Marcar como riesgo. |
| **Reino Unido** | UK GDPR: 13 años; *Children's Code* (AADC); *Online Safety Act*. Restricción de redes sociales a menores de 16 anunciada para 2027 [S]. | Con 18+ no aplica el código de menores en sentido estricto, pero sí si se estima probable el acceso de menores. |

### 3.3 México y Latinoamérica (el dueño es hispanohablante; país sin confirmar)

| País / norma | Resumen | Efecto |
|---|---|---|
| **México, LFPDPPP (nueva ley publicada en el DOF el 20-mar-2025, vigente desde el 21-mar-2025)** | Consentimiento libre, específico e informado; nuevo consentimiento si cambia la finalidad; derechos **ARCO** gratuitos (solo costos de reproducción/envío) con cancelación ampliada a sistemas y archivos; oposición ante decisiones automatizadas con efecto significativo [S]. La ley no define edad de consentimiento digital [S]; menores de 18 actúan por patria potestad según el Código Civil [C]. La autoridad pasó a ser la Secretaría competente (no el INAI) [C; no confirmado]. | **Aviso de privacidad** integral y simplificado, canal ARCO. El borrador de privacidad incluye un apartado ARCO. Verificar reglamento y lineamientos que sigan en vigor. |
| **España, LOPDGDD art. 7** | 14 años (ver arriba) [V]. | Si se aceptaran menores, 14-15 tendrían reglas distintas de los 16+. |
| **Brasil, ECA Digital (Ley 15.211/2025)** | En vigor desde el **17-mar-2026**; supervisa la ANPD; prohíbe la autodeclaración para contenido impropio para menores de 18 y exige vincular a un responsable los perfiles de menores de 16 en redes sociales (no hay prohibición general) [S]. | Si hay usuarios en Brasil y el servicio "puede ser accedido por menores", puede requerir mecanismos de verificación. Otro motivo para marcar **[J]**. Posible exclusión geográfica de Brasil si no se puede cumplir (§6.7). |
| **Argentina, Ley 25.326** | Consentimiento libre, expreso e informado por escrito o medio equivalente; sin edad específica; proyecto 1114-D-2026 propone prohibir cuentas a menores de 13 y exigir consentimiento parental verificable de 14 a 16 [S]. | Seguir el estándar de GDPR + autorización. |
| **Colombia, Ley 1581/2012** | Protección reforzada a datos de niños y adolescentes (interés superior); proyecto en trámite sobre verificación de edad en redes [S/C]. | Los datos de menores solo con autorización del representante y finalidad adecuada. |
| **Chile, Ley 21.719 (nueva ley de datos)** | Publicada en dic-2024 con entrada en vigor diferida (prevista para **dic-2026** [C, verificar]); trata datos de menores con reglas especiales y fija umbrales por edad [C]. | Revisar antes del lanzamiento si hay usuarios chilenos. |
| **Otros (Perú, Uruguay, Ecuador, etc.)** | No investigados. | Pendiente. |

> Sobre la mayoría de edad: es 18 años en la mayoría de los países hispanohablantes, pero hay excepciones locales **[J]**. Por eso el texto de declaración debe decir "18 años o más, o la mayoría de edad de tu país si es mayor".

### 3.4 Qué implica para un servicio que clona voces

- La voz es un **dato personal** y puede ser **biométrico**; el consentimiento debe ser explícito, específico, revocable y de la persona titular de la voz (no solo del usuario que sube el archivo).
- La suplantación y el fraude son riesgos de responsabilidad directa o indirecta (derechos de voz e imagen; leyes penales de fraude y de deepfake íntimo, que varían por país [J]).
- Los menores aumentan el riesgo de cada uno de los puntos anteriores (voz de un menor es dato de menor; imágenes sexuales de menores generadas con IA son delito en la mayoría de países).

### 3.5 Fuentes de §3

- COPPA 2025: [Hunton](https://www.hunton.com/privacy-and-information-security-law/ftc-publishes-final-coppa-rule-amendments), [Loeb](https://www.loeb.com/en/insights/publications/2025/05/childrens-online-privacy-in-2025-the-amended-coppa-rule), [Securiti](https://securiti.ai/ftc-coppa-final-rule-amendments/). Leer también el texto en el Federal Register.
- RGPD art. 8 por país: [Privacy Design](https://privacydesign.ch/kb/ages/), [Clarip](https://www.clarip.com/data-privacy/gdpr-child-consent/), [AEPD (España)](https://www.aepd.es/preguntas-frecuentes/10-menores-y-educacion/FAQ-1001-cual-es-la-edad-para-que-los-menores-puedan-prestar-consentimiento-para-tratar-sus-datos-personales).
- España, proyecto de ley de menores en entornos digitales: [Congreso (BOCG)](https://www.congreso.es/public_oficiales/L15/CONG/BOCG/A/BOCG-15-A-52-1.PDF), [UOC](https://blogs.uoc.edu/edcp/es/proyecto-ley-organica-proteccion-menores-entornos-digitales-2/).
- DSA art. 28 y directrices: [DSA Observatory](https://dsa-observatory.eu/2025/07/31/do-the-dsa-guidelines-on-protecting-minors-online-strike-the-right-balance/), [PLMJ](https://www.plmj.com/en/knowledge/informative-notes/Guidelines-for-the-protection-of-minors-under-the-Digital-Services-Act/33972/), [texto del art. 28](https://www.eu-digital-services-act.com/Digital_Services_Act_Article_28.html).
- AI Act art. 50 y Omnibus: [Usercentrics](https://usercentrics.com/knowledge-hub/eu-ai-act-high-risk-delay-article-50-transparency-consent/), [Cloud Security Alliance](https://labs.cloudsecurityalliance.org/research/csa-research-note-eu-ai-act-article50-watermarking-deadline/), [Gibson Dunn](https://www.gibsondunn.com/eu-ai-act-omnibus-agreement-postponed-high-risk-deadlines-and-other-key-changes/). Verificar el Reglamento (UE) 2026/1744 y el art. 50 en el Diario Oficial.
- México: [LFPDPPP (Cámara de Diputados)](https://www.diputados.gob.mx/LeyesBiblio/pdf_mov/Ley_Federal_de_Proteccion_de_Datos_Personales-Posesion-Particulares.pdf), [SAE&CIA](https://www.sae-cia.com/nueva-ley-federal-proteccion-de-datos-personales-en-posesion-de-los-particulares/).
- Brasil: [Machado Meyer](https://www.machadomeyer.com.br/pt/inteligencia-juridica/publicacoes-ij/direito-digital/estatuto-digital-da-crianca-e-do-adolescente-lei-n-15-211-2025-entra-em-vigor-em-17-de-marco-de-2026), [Lefosse](https://lefosse.com/noticias/alerta/eca-digital-entra-em-vigor-em-17-de-marco-como-se-preparar/).
- Argentina, Colombia, Chile: [Abogados.com.ar](https://abogados.com.ar/proteccion-de-los-menores-en-el-proyecto-de-ley-de-datos-personales/22478), [Hiwave: LATAM](https://hiwavemakers.com/es/blog/leyes-edad-redes-sociales-latam-2026/).
- Voz y biometría: [Voice Data Consent (IPTO)](https://www.ipto.ai/articles/voice-data-consent/), [Voice Recordings under BIPA](https://sendpotion.com/feeds/blog/voice-recordings-biometric-identifiers-bipa).
- Derechos de voz e imagen: [Rinzara: ¿es legal clonar voces en 2026?](https://rinzara.com/articles/is-ai-voice-cloning-legal-2026), [Voice Cloning Lawsuit roundup](https://voxbooster.com/blog/voice-cloning-legal-cases-2026-roundup/).
- DMCA: [Copyright Office §512](https://www.copyright.gov/512/).

---

## 4. Opciones para Ferimenty respecto a menores

| Opción | Cómo funciona | Ventajas | Riesgos y costos |
|---|---|---|---|
| **A. 18+ con declaración de edad y bloqueo** | Casilla obligatoria "tengo 18 años o más (o la mayoría de edad de mi país)" en el registro; sin ella no se crea la cuenta. No se guarda fecha de nacimiento. Baja inmediata ante indicios de menor. | Coherente con "solo correo y usuario" (05 §0.1). Sin consentimiento parental ni proveedores terceros. Simplifica COPPA y GDPR art. 8 (el servicio no se dirige a niños). Una sola versión de términos. | La autodeclaración es fácil de falsear; no basta por sí sola si el servicio "puede ser accedido por menores" (DSA/ECA Digital) [S]. Hay que evitar atraer a menores (marketing, estética, temas). Obligación de actuar ante conocimiento real. |
| **B. 13/14+ con consentimiento parental** | Registro con fecha de nacimiento; entre 13 y 17 se pide correo del padre/tutor y consentimiento; la edad umbral varía por país (13-16). | Mercado más amplio. Cumple con el modelo "cuenta supervisada". | Exige **verificar al padre** (tarjeta, documento, firma), guardar datos adicionales (fecha de nacimiento, correo del padre, consentimiento), panel parental, tabla de edades por país, COPPA verificable si hay menores de 13. Choca con 05 §0.1 y 06 DAT-04. **La clonación de voz de un menor** es el caso más delicado (dato biométrico de menor; consentimiento de ambos). Más moderación. Costos legales y de ingeniería altos para un equipo de 1-3. |
| **C. Solo mayores, con verificación real** (documento o estimación facial por un tercero) | Como A, pero con un proveedor de verificación (tipo Persona) antes de usar la clonación o antes de crear la cuenta. | Mayor protección jurídica; coherente con la tendencia (Roblox, Discord, OpenAI). | Procesa un dato biométrico o documental de cada usuario (contradice la minimización), dependencia y costo de un tercero, fricción de registro, falsos positivos. Reservado para el futuro. |
| **D. Sin restricción de edad** | Nada. | Ninguna fricción. | Inaceptable: sin base para consentimiento; riesgo COPPA y GDPR; la clonación de voz amplifica el daño. **Descartada.** |

### 4.1 Opción combinada recomendable como evolución

A en el MVP; si se activan los disparadores (§6.6), pasar a C **solo para la función de clonación de voz** (la más riesgosa) y no para toda la cuenta, o evaluar B con asesoría.

---

## 5. Recomendación para el MVP

**Opción A: servicio para mayores de 18 años, con declaración de edad, bloqueo y baja inmediata.** Es la menos costosa que mantiene una postura jurídica defendible y es la única compatible con la minimización de datos actual.

Condiciones que la hacen defendible (todas deben cumplirse):

1. El servicio **no se dirige a menores**: sin personajes infantiles en la marca, sin marketing en canales infantiles, sin ejemplos o plantillas pensadas para niños en la landing.
2. La declaración es **explícita, separada** (casilla propia, sin marcar de antemano) y se **versiona** (`terminos.version`).
3. Hay un **procedimiento de baja inmediata** si se descubre un menor (aviso de un padre, denuncia, declaración en un guion), con borrado sin periodo de gracia (05 §9.2, "borrado inmediato"; 9.3 admin `usuario_eliminar`).
4. La clonación de voz exige además su propio consentimiento (política de voz).
5. Hay **disparadores de reevaluación** (§6.6).
6. Un abogado revisa antes de lanzar, **especialmente** si habrá usuarios en la UE (art. 8, art. 9), Brasil (ECA Digital) o Illinois/Texas (biometría).

---

## 6. Flujo de registro y su reflejo en datos y UI (propuesta; no edita 05 ni 07)

### 6.1 Flujo

```
/registro
  Correo, usuario, contraseña
  [ ] Declaro que soy mayor de 18 años (o la mayoría de edad local, si es mayor)      <- casilla propia, voluntaria, sin premarcar
  [ ] Acepto los Términos, el Contrato de licencia de uso, la Política de uso aceptable
      y de contenido, la Política de voz clonada y la Política de privacidad (enlaces al texto)
  (Cookies: aviso informativo; solo cookies esenciales, sin casilla)
  [Crear cuenta]
     |
     +- casilla de edad sin marcar -> no se envía nada; mensaje: "Ferimenty es solo para personas mayores de edad."
     |
     +- ok -> POST /api/auth/registro (el servidor exige mayoria_declarada=true y la versión vigente exacta + hash de cada documento mostrado; si no, 400/409 y no crea nada)
            -> respuesta idéntica exista o no el correo (06 AUT-06)
            -> correo con enlace/código de verificación
/verificar (correo)  -> usuario pasa de pendiente_verificacion a activo
/entrar (correo/usuario + contraseña) -> paso 2 por correo (A2F) en cada sesión nueva (06 §4.2 punto 5)
/app/voz (primer uso de clonación) -> consentimiento específico de voz (política de voz)
```

### 6.2 Reflejo en datos (mínimos)

- **No** se añade fecha de nacimiento, edad, ni bandera de "menor".
- **Verificado el 2026-11-17: la casilla ya es voluntaria, sin fecha de nacimiento y coherente en 04, 05, 06 y los borradores.** La evidencia ya no vive solo en `usuarios.terminos`: cada documento mostrado (incluido el texto de la casilla 18+) es una fila de `aceptaciones` (05 §3.21) con versión, hash del texto exacto, idioma, fecha UTC y acción; `usuarios.terminos` queda como copia de lectura rápida `{acuerdo_version, aceptado_en, mayoria_declarada, aceptacion_id}`. Sin IP (05 §10).
- `usuarios.suspension.motivo_codigo` y `auditoria_admin.motivo` ganan el código `menor_detectado` (código, no texto libre).
- Como el validador de `usuarios` tiene `additionalProperties: false` (05 §10 "Prohibido"), este campo exige una **migración** y revisión de datos personales; es un dato de cumplimiento, no personal adicional.
- Si el usuario declara ser menor, **no se crea nada** (ni cuenta ni registro de rechazo). Para no volver a pedir la edad tras un rechazo se puede usar `sessionStorage` en el navegador (por pestaña, solo funcional; no se envía al servidor). Es un mitigador débil y sencillo de burlar; no se recomienda guardar el correo del rechazado en BD (se contradiría con 05 §10).
- `voces_referencia` (05 §3.10) guarda `consentimiento` y, **por cada muestra subida**, `atestacion` (versión y hash del texto, idioma, fecha UTC, declaraciones, y su fila en `aceptaciones`) y `titular.tipo` (`propia` o `tercero_autorizado`); la atestación incluye que el titular es mayor de edad (la voz de un menor no puede subirse; §8). Sin IP.
- Tabla nueva `reportes` (ya definida en 05 §3.19; abuso, voz, derechos de autor, menores) con `{tipo, objetivo, estado, creado_en, atendido_en, resolucion_codigo}` y correo del denunciante solo si éste quiere respuesta, con retención corta (por ejemplo 12 meses, igual que la auditoría). Marcar `[D]` para la próxima revisión de 05.

### 6.3 Reflejo en la UI (07)

- `/registro` (07 §4.2): añadir la casilla de edad y la de contraseña (el wireframe actual no la tiene; ver §12). El texto de aceptación enlaza a `/terminos`, `/uso-aceptable`, `/privacidad`.
- Pie de página de la landing y de `/app`: enlaces a términos, privacidad, cookies, uso aceptable, voz clonada, contenido y moderación, **"Reportar abuso"**, y contacto de derechos de autor.
- `/app/voz` (07 §4.11): en **cada subida** se muestra el texto completo de la atestación (§8.1) con una casilla sin premarcar, y el aviso de prohibición (no voces de terceros sin permiso ni de figuras públicas); botón "Reportar abuso".
- `/app/cuenta`: botón de exportación y de borrado (ya en 07 §4.12) con plazos reales: 7 días de gracia, retención de copias de seguridad de hasta 35 días.
- Rótulo "Generado con IA" en el reproductor y en las descargas, y en metadatos (§8.3).

### 6.4 Texto sugerido de la casilla

> Declaro que soy mayor de 18 años (o de la mayoría de edad de mi país, si es mayor). Ferimenty no está dirigido a menores.

> *EN:* I declare that I am over 18 years old (or of the age of majority in my country, if higher). Ferimenty is not directed at minors.

El texto de la casilla es un documento versionado (`mayoria_edad`) y su hash se registra al aceptarla.

### 6.5 Si se detecta un menor

Procedimiento completo, plazos, plantillas y simulacros: doc 13 Parte A. Resumen:

1. **Suspensión inmediata** (`estado = suspendido_menor`, 05 §3.1): sesiones revocadas, trabajos cancelados, voces bloqueadas, sin login (respuesta genérica). Los datos aún existen para poder revertir un falso positivo.
2. **Verificación humana corta**: objetivo <= 24 h, **tope de 72 h**; no es periodo de gracia para el usuario sino control contra denuncias falsas. Al vencer el tope se ejecuta el borrado salvo reversión explícita.
3. **Borrado inmediato** sin los 7 días de gracia (saga de 05 §9.2 con `eliminacion.inmediata = true`), incluida voz y derivados.
4. **Bloqueo del re-registro con el mismo correo**: se guarda solo un HMAC del correo (pepper del servidor) en `correos_bloqueados` (05 §3.23), 24 meses [J]; el registro responde como uno normal y no se registra el intento. Quien use otro correo lo evade (limitación asumida, sin verificación de edad).
5. Notificar por correo si todavía es posible, **sin reabrir el caso** (plantillas de 13 §5).
6. Dejar en `auditoria_admin` las acciones `menor_suspender`, `menor_verificar`, `menor_borrar` o `menor_revertir` y `bloqueo_correo_alta`, sin datos personales.
7. Si el aviso lo trae un padre/tutor: confirmar el borrado en el plazo de la política de privacidad.

### 6.6 Disparadores para reevaluar (y pasar a verificación o a consentimiento parental)

- Dos o más casos de menores detectados en un trimestre.
- Un regulador, o un padre, contacta con una queja.
- Campañas de marketing orientadas a un público juvenil.
- Lanzar compartir público, galería o comunidad (DSA art. 28 y ECA Digital pasan a ser más relevantes).
- Expansión a países con verificación obligatoria (p. ej. Brasil).
- Pagos (la edad contractual, PCI, etc.).

### 6.7 Exclusión geográfica (opcional)

Si el abogado indica que no se puede cumplir una ley local (p. ej. verificación en Brasil, biometría en Illinois), una salida es **no ofrecer el servicio** en esa jurisdicción en los términos (cláusula de ámbito) y bloquear el registro. Esto se decide con asesoría **[J]**.

---

## 7. Riesgos específicos de la clonación de voz

| Riesgo | Descripción | Mitigación (existente en 05/06 o propuesta) |
|---|---|---|
| **Suplantación y deepfake** | Un usuario sube la voz de una persona (famosa, ex pareja, jefe) y genera audio engañoso o fraudulento. | 06 VOZ-01 (consentimiento y, en Post, frase de verificación leída por el titular), VOZ-04 (solo el propietario usa la voz; límite de voces por cuenta; aviso de IA; denuncia y baja), AUP con prohibición explícita (§9). Aviso en el producto de que no se permite ninguna voz ajena sin autorización escrita. |
| **Consentimiento de la persona clonada** | El usuario puede no ser la persona cuya voz sube. | Declaración jurídica de propiedad o autorización; el usuario conserva la prueba de autorización y puede ser requerido; la plataforma puede pedirla; ante denuncia se suspende la voz. La frase de verificación aleatoria (Post) aumenta la fiabilidad. |
| **Voces de menores** | La voz de un menor es dato de menor. | Prohibido subir voces de menores (política de voz). |
| **Dato biométrico** | El embedding puede considerarse *voiceprint* (BIPA/CUBI, GDPR art. 9, COPPA si fuera menor). | Consentimiento explícito, finalidad única de síntesis, retención 180 días tras el último uso, borrado inmediato por el usuario, el admin no escucha, sin entrenar ni evaluar con la voz, sin compartir; DPIA breve (06 VOZ-07). Pendiente confirmar con abogado si hace falta aviso adicional en Illinois/Texas. |
| **Contenido prohibido** | Mensajes de odio, sexuales con personas reales, desinformación política, fraude (p. ej. "tu hijo secuestrado"), contenido sexual con menores. | AUP y política de contenido; detección en el guion antes de la síntesis (filtro de palabras y LLM de moderación, ver [D] del borrador de contenido); canal de denuncia; suspensión. |
| **Voces de famosos** | Alto riesgo de derechos de imagen y voz. | 06 VOZ-04 (Post: lista de voces protegidas). En el MVP: cláusula y, si es viable, revisión manual de denuncias. |
| **Uso fuera de la plataforma** | Usuario descarga el video y lo usa para fraude. | Marcado técnico y aviso (AI Act art. 50 [S]); prohibición contractual; cooperar con autoridades. |
| **Brecha de la muestra** | Filtración de voces. | 06 VOZ-05, DAT-01/03: cifrado en reposo, 0600, backups cifrados. |
| **Licencia del modelo** | El modelo de TTS prohíbe suplantación sin consentimiento (Kyutai: condición de acceso a la clonación [S]). | Los términos de Ferimenty **deben ser iguales o más estrictos** que los del modelo para no incumplir la licencia aguas arriba. |

---

## 8. Voz clonada: reglas para los documentos

1. **Quién puede subir una voz:** solo una persona mayor de edad que es la titular de la voz, o que tiene **autorización expresa, específica y vigente** de la persona titular (también mayor de edad). Nunca figuras públicas ni terceros sin permiso.
2. **Atestación en cada subida** (§8.1): el usuario declara, **cada vez**, que tiene los derechos o el permiso expreso del titular y que usará la voz solo en sus videos. Se registra por muestra con versión, hash del texto y fecha UTC; sin IP.
3. **Consentimiento versionado** (`consentimiento.texto_version`) con finalidad única: sintetizar narración para los proyectos del propio usuario. Alcance: solo ese usuario.
4. **Medidas adicionales de bajo costo, sin datos nuevos:** límite de 3 voces **propias** por cuenta (en el servidor; las 2 voces incluidas no cuentan); prohibición explícita de imitar a terceros sin permiso y de figuras públicas (aviso junto al botón de subir y en la AUP); señal interna si la misma muestra (hash) aparece en dos cuentas; botón y formulario de reporte; **bloqueo automático e inmediato de la voz tras una denuncia con objetivo identificable** (`estado = bloqueada`; solo una decisión humana la restablece) y retirada si no se acredita la autorización (06 VOZ-08..VOZ-13).
5. **Revocación:** borrar la voz equivale a revocar; borrado inmediato en BD y archivos (05 §3.10); los videos ya generados no se borran salvo que el usuario lo pida; al borrar la cuenta sí.
6. **Marcado de contenido sintético:** audio y video exportados llevan aviso y metadatos de "generado con IA" (06 SIN-01/SIN-02; AI Act art. 50 [S]).
7. **Un tercero titular de voz** (o su representante) puede pedir la retirada (formulario de denuncia `/reportar`). La voz con objetivo identificable se **bloquea de forma automática e inmediata** (estado `bloqueada`, 05 §3.10) y queda bloqueada hasta que una persona decida; primera revisión humana: objetivo 24 h, tope 72 h [POR COMPLETAR]. El usuario subidor puede presentar una **contranotificación** (ver §12.9 y doc 13 §8.5).
8. **No entrenar:** la voz no se usa para entrenar ni afinar modelos, ni para evaluar, ni se comparte con terceros.
9. **Voces incluidas:** las 2 voces gratis del producto son sintéticas y no requieren consentimiento ni atestación; no pueden usarse para suplantar a nadie y sus atribuciones se muestran en "Créditos y licencias" (doc 12 §4).

### 8.1 Texto de la atestación (se muestra completo y se acepta en CADA subida)

Versión `voz-atestacion-2026-11-r1` [POR COMPLETAR: revisión del abogado]. Una sola casilla sin premarcar; el hash SHA-256 del texto mostrado en el idioma de la interfaz se guarda con la fecha UTC.

**ES**

> **Declaro, bajo mi responsabilidad, que:**
> 1. La voz de esta grabación **es mía**, o su titular, **mayor de edad**, me ha dado **autorización expresa, específica y vigente** para clonarla y usarla en mis videos en Ferimenty, y puedo demostrarlo si se me pide.
> 2. **No** es la voz de un menor, ni de una persona fallecida sin autorización de quien legalmente corresponda, ni de una **figura pública** ni de **ninguna otra persona sin su permiso**.
> 3. Usaré esta voz **solo en mis propios videos**. **No** la usaré para imitar a otra persona, hacerme pasar por ella, engañar, estafar ni difamar, y **no quitaré** el aviso de contenido generado por IA.
> 4. Entiendo que Ferimenty **bloqueará la voz de inmediato** si recibe una denuncia y podrá **borrarla** y retirar los videos asociados si la denuncia procede, que puedo presentar una contranotificación, que puedo borrarla cuando quiera, y que **soy responsable** ante el titular de la voz y ante terceros por el uso que haga de ella.

**EN**

> **I declare, under my own responsibility, that:**
> 1. The voice in this recording **is mine**, or its owner, who is **of legal age**, has given me **express, specific and current permission** to clone it and use it in my videos on Ferimenty, and I can prove it if asked.
> 2. It is **not** the voice of a minor, of a deceased person without authorization from whoever is legally entitled, of a **public figure**, or of **any other person without their permission**.
> 3. I will use this voice **only in my own videos**. I will **not** use it to imitate or impersonate another person, to deceive, defraud or defame, and I will **not remove** the AI-generated content notice.
> 4. I understand that Ferimenty will **block the voice immediately** if it receives a report and may **delete** it and withdraw the related videos if the report is upheld, that I can submit a counter-notice, that I can delete it at any time, and that **I am responsible** to the voice owner and to third parties for how I use it.

Las cinco declaraciones registradas son: `titular_o_autorizado`, `titular_mayor_de_edad`, `no_figura_publica_ni_tercero_sin_permiso`, `solo_mis_videos`, `no_suplantar`. El texto vigente está en `docs/legal/politica-de-voz-clonada-y-consentimiento.md` §3.

### 8.2 Qué hace y qué NO hace el disclaimer (para el dueño y el abogado)

**Qué sí hace** (todo es de valor práctico, no una garantía): traslada al usuario la responsabilidad contractual (base para suspender, cerrar la cuenta y reclamar por indemnidad, Términos 13.4); documenta la buena fe de la plataforma y que el usuario fue advertido; dificulta alegar desconocimiento; crea una prueba por muestra (versión + hash + fecha) y un acto de fricción que disuade el abuso casual.

**Qué NO hace: no exime por sí solo a la plataforma.** Razones (verificar cada una con el abogado; la mayoría son [C] o [S] y no se verificaron en fuente primaria):
1. **La persona clonada no es parte del contrato.** Ni el disclaimer ni los Términos le quitan sus derechos de voz, imagen e intimidad (derechos de la personalidad; derecho de publicidad en EE. UU. y leyes estatales recientes sobre voz sintética, p. ej. Tennessee ELVIS Act 2024 [C]; LO 1/1982 en España [C]; derechos de la personalidad en México [C, J]). Esa persona puede reclamar a quien produce el contenido, y puede intentar reclamar también a la plataforma si esta contribuyó, ofreció la herramienta de forma negligente o tuvo conocimiento y no actuó [J].
2. **Aviso y retirada (notice and takedown).** Las exenciones de responsabilidad de intermediarios (DMCA 512 en EE. UU. para derechos de autor; DSA arts. 6 y 16 en la UE [S]) se condicionan a **actuar con prontitud al recibir una notificación**. Un disclaimer del usuario no sustituye ese deber. La DMCA no cubre voz o imagen; por eso hace falta el mecanismo propio de §8 y de la política de voz (bloqueo preventivo, retirada). Tras recibir un aviso con detalle suficiente, seguir ofreciendo la voz puede hacer perder la protección y generar responsabilidad directa.
3. **AI Act art. 50 [S]:** las obligaciones de marcar en formato legible por máquina el audio sintético (proveedor) y de revelar los *deepfakes* (quien los despliega) son **deberes legales, no renunciables por contrato**; no se trasladan al usuario con una casilla. Cumple SIN-01 y SIN-02 aunque el usuario haya declarado todo.
4. **Protección de datos del titular de la voz.** Si el titular es un tercero, Ferimenty trata su voz (posible dato biométrico, RGPD art. 9) y necesita **su** base legal y cumplir el deber de información (art. 14); la declaración del usuario de que tiene permiso **no equivale** al consentimiento explícito de ese tercero ante la autoridad. Mitigación: finalidad estricta, prohibir voces de terceros salvo autorización documentada, atender de inmediato a los titulares, y que el abogado decida si basta con la declaración o hace falta una verificación reforzada (frase leída por el titular, 06 VOZ-01 Post) [J].
5. **Cláusulas de exención y consumo.** En la UE y México, las cláusulas que limitan en exceso la responsabilidad del proveedor o la trasladan al consumidor pueden ser abusivas o nulas (Directiva 93/13 y normas de consumo [S]); el disclaimer es una declaración del usuario sobre hechos, no una exención de la plataforma, y debe redactarse así.
6. **Delitos y daños graves** (fraude, deepfake íntimo, contenido con menores) no se cubren con declaraciones; obligan a cooperar con las autoridades.

Conclusión operativa: el disclaimer es **una capa** junto con (a) prohibiciones claras, (b) límite de voces, (c) denuncia y bloqueo en 24-72 h, (d) marcado de IA, (e) borrado a petición y (f) cooperación con titulares y autoridades. Quitar cualquiera de las otras capas por "tener ya el disclaimer" aumenta el riesgo.

---

## 9. Contenido prohibido y moderación (resumen)

- Prohibiciones esenciales: contenido sexual con menores (tolerancia cero; reportar a autoridad competente, p. ej. NCMEC en EE. UU. [C]), contenido sexual explícito con personas reales, suplantación y fraude, acoso, odio, incitación a violencia, desinformación electoral, infracción de derechos, malware (HTML/SVG malicioso, 06 REN).
- Filtros: entrada (idea y guion) y salida (guion aprobado antes de la síntesis), con registro mínimo del motivo (código, no texto).
- **Sin moderación humana del contenido privado por defecto** (05/07: el admin no ve contenido sin dejar `proyecto_ver` auditado con motivo). La política de contenido describe esa excepción.
- Canal de denuncia por formulario y correo; tiempos objetivo y registro mínimo.

---

## 10. Propiedad intelectual, DMCA y retirada

### 10.1 Propiedad de lo generado

- La Oficina de Copyright de EE. UU. concluye (informe Parte 2, 29-ene-2025) que el contenido generado **puramente a partir de instrucciones** no es registrable; las modificaciones, selección y arreglo creativo de un humano pueden serlo, caso por caso [V/S]. En la UE y otros países el criterio de autoría humana también aplica [J].
- Por eso **los términos no deben prometer que el usuario tenga derechos de autor**. Se redacta como: Ferimenty **cede al usuario, en la medida permitida, los derechos que pudiera tener** sobre la salida y le da una **licencia amplia de uso** (incluido comercial, **si la licencia de los modelos lo permite**); no garantiza protegibilidad ni ausencia de similitud con obras de terceros.
- El usuario conserva la titularidad de lo que aporta (idea, texto, voz con autorización) y concede a Ferimenty una licencia limitada para procesarlo.
- La marca "Ferimenty" y el código son del titular; se prohíbe la extracción de modelos y la ingeniería inversa.

### 10.2 Licencias de los modelos (conflicto con promesas comerciales)

| Modelo | Estado | Consecuencia para los términos |
|---|---|---|
| **TwIL-8B** (guion/código) | **webAI Non-Commercial License 1.0**; no se sabe si cubre las salidas (03) | Perfil `local-nc` solo para el dueño. **Prohibido en producción** y no se declara licencia comercial sobre salidas generadas con él. Hasta aclarar, no publicar a terceros nada generado con TwIL. |
| **Qwen3-4B** (guion) | Apache 2.0 [C; confirmar] | Sin restricción conocida; confirmar en la ficha. |
| **Pocket TTS (Kyutai)** | Código MIT; pesos en **conflicto: CC BY 4.0 vs MIT**; clonación con acceso condicionado a no usarla sin consentimiento ni para fines ilegales [S] | Si CC BY 4.0: **atribución** visible (en `/terminos` o en la pantalla "acerca de"). Aceptar la condición de uso de Kyutai y reflejarla en la AUP. Guardar copia de la licencia en el repo. Pendiente leer la ficha oficial `kyutai/pocket-tts`. |
| Alternativas (Kokoro, OpenVoice, Chatterbox) | Ver 03 | Revisar licencias antes de cambiar. |

Atribuciones: los términos y la página "acerca de" listan los componentes de terceros y sus licencias **[POR COMPLETAR tras la revisión]**.

### 10.3 DMCA (EE. UU.) y retirada (notice and takedown)

- **Agente designado** registrado en la Oficina de Copyright (renovar cada 3 años [S]) y datos visibles en la web. **[POR COMPLETAR: nombre del agente, dirección, correo]**.
- **Procedimiento:** aviso con los elementos legales -> retirada o desactivación expedita -> notificar al usuario -> contra-aviso -> restablecimiento en 10-14 días hábiles si el denunciante no demuestra una demanda [S].
- **Política de infractores reincidentes:** cierre de cuenta tras [POR COMPLETAR: p. ej. 3] avisos válidos.
- Como el MVP es privado (sin difusión pública), las denuncias serán más escasas, pero el puerto seguro conviene tenerlo desde el inicio por si un usuario sube material protegido (guion, música, voz).
- **Fuera de EE. UU.:** DSA art. 16 (notificación y acción) si se opera en la UE; otros regímenes [J]. El mismo formulario y buzón sirven.
- **Derechos de voz/imagen** no se rigen por DMCA: tienen su propia vía de denuncia (política de voz y contenido).

---

## 11. Retención, borrado y derechos del titular

Se alinean los borradores con 05 §9 (propuestas por confirmar según README).

| Dato | Retención |
|---|---|
| Cuenta sin verificar | 7 días |
| Sesiones | Usuarios: 14 días absolutos; 24 h de inactividad (admin: 8 h y 60 min) |
| Proyecto borrado por el usuario | Papelera 7 días |
| Proyectos activos | Mientras exista la cuenta; aviso a los 12 meses sin acceso y borrado a los 18 [E, por confirmar] |
| Video final | **21 días** (configurable 14-30) |
| Muestra de voz propia y derivados (cifrados por archivo; borrado criptográfico) | **180 días** tras el último uso (aviso a los 150) o antes si el usuario la borra. Las voces incluidas no caducan |
| **Bloqueo de re-registro** (`correos_bloqueados`: HMAC del correo, sin correo) y **huella de muestras de voz dadas de baja** (`huellas_bloqueadas`: SHA-256, sin audio) | **24 meses** [J, abogado] (05 §3.23-3.24) |
| Casos de `reportes` (mínimo, sin contacto) y contranotificación | Contacto y descripción al cerrar; contranotificación cierre + 90 días; registro mínimo 12 meses tras el cierre |
| Trabajos terminados | 30 días |
| Auditoría admin | 12 meses (sin datos personales) |
| Logs de la app | 14-30 días, sin correo |
| Logs del proxy | <= 14 días, anonimizados |
| Copias de seguridad | Hasta 35 días (las lápidas reaplican borrados al restaurar) |
| Borrado de cuenta | 7 días de gracia; borrado inmediato a petición |
| Lápida de borrado | 60 días, sin correo ni usuario |
| **Evidencia de aceptaciones** (`aceptaciones`: versión, hash, fecha UTC, idioma, acción; sin IP ni correo) | Vida de la cuenta **+ 5 años tras el cierre** [J, POR COMPLETAR: abogado] (justificación y alternativa de 10 años para México en 05 §3.21) |
| Catálogo de textos legales (`documentos_legales`) | Indefinida (sin datos personales) |

**Derechos** (GDPR arts. 15-22; ARCO en México): acceso, rectificación, cancelación/supresión, oposición, limitación, portabilidad (exportación ZIP, 05 §9.2.7), retirada del consentimiento de voz. Plazo de respuesta: [POR COMPLETAR]; por defecto 1 mes (GDPR) / 20 días hábiles (plazo de México [C; verificar en la nueva ley]).

---

## 12. Inconsistencias y decisiones abiertas detectadas (para el dueño)

1. **Login: RESUELTA.** 07 §4.2-§4.4 ya describen contraseña + código por correo, coherentes con 06 AUT-09. Los borradores legales asumen contraseña + código por correo.
2. **IP en el consentimiento: RESUELTA** (unificado en no guardar IP). 05 §3.10, 06 VOZ-01, el README y la política de voz guardan solo marca de tiempo, versión del texto y hash del archivo de muestra. La prueba es más débil sin IP: si el abogado exige lo contrario, se añade con migración (nota en 05 §3.10).
3. **Marca técnica del audio sintético: RESUELTA en parte.** 06 §4.19 fija como MVP el aviso visible y los metadatos legibles por máquina (SIN-01, SIN-02) y deja en Post la marca de agua robusta / C2PA (SIN-03); si el abogado confirma que el AI Act art. 50(2) [S] la exige desde el lanzamiento en la UE, SIN-03 pasa a MVP.
4. **Orden de estados, retención de proyectos (18 meses) y plazo de video (21 días)** siguen "por confirmar" en el README; los borradores los usan como datos vigentes y deben actualizarse si cambian.
5. **País del titular y jurisdicción:** desconocido. Todos los borradores tienen `[POR COMPLETAR]` para país, ley aplicable, domicilio y tribunales.
6. **Hosting de workers:** si los workers son de terceros, la muestra de voz saldría del VPS (06 pregunta 4); la política de privacidad debe listar encargados y transferencias.
7. **Contrato de usuario y términos:** se mantiene separado el archivo de licencia de uso, **pero se acepta con una sola casilla** junto con los términos (el contrato se incorpora por referencia). Razón: la licencia (propiedad de salidas, licencia sobre contenido del usuario, modelos de terceros) es la parte que más conviene que revise y actualice el abogado de forma independiente; en la interfaz se evita fatiga de casillas.
8. **Cookies:** el diseño usa solo la cookie de sesión (esencial). Si luego se añade analítica o tercero, la política y el consentimiento cambian.
9. **Tabla `reportes`: RESUELTA.** Añadida a 05 §3.19 (con retención, acceso admin y campos de contranotificación, acuse, retención legal, apelación y strike) y controlada por 06 MOD-01..MOD-07; `terminos.mayoria_declarada` está en 05 §3.1 (EDAD-01). **Contranotificación** (decisión de doc 13 §8.5): la voz sigue bloqueada hasta que una persona decida; el usuario subidor tiene 10 días corridos para presentarla (<= 1500 caracteres, sin archivos de audio ni documentos), decisión humana en <= 10 días hábiles, sin comparar con el denunciante salvo obligación legal [J]. Es el mismo patrón de §10.3 (DMCA §512(g)) y de DSA art. 16-17 y 20-21 [S][J].
10. **Pagos:** si se añaden, revisar edad contractual, consumidores y PCI.
11. **Aceptación de la política de voz en el registro y atestación por muestra:** la política de voz se muestra y se acepta en el alta (con el paquete) y además cada subida exige su atestación; no son redundantes (la primera es informativa sobre las reglas; la segunda es la declaración sobre una voz concreta).
12. **Plazo de retención de `aceptaciones` (5 años tras el cierre) y falta de IP:** propuestas [J] (05 §3.21). El abogado decide el plazo y si se guarda un `correo_hmac`, `ip_hash` o firma.
13. **Cambios a los documentos:** la propuesta del dueño (aceptación tácita tras X horas) **no se adopta tal cual**; ver §14.2-14.4. Los borradores de Términos 14, Privacidad 13 y AUP 6 se alinean con esa política.

## 13. Próximos pasos sugeridos

1. Elegir el país del titular y consultar con un abogado de datos/IA de ese país y, si habrá usuarios en la UE, de la UE.
2. Completar los `[POR COMPLETAR]` de `docs/legal/`.
3. Leer y archivar las licencias oficiales de Pocket TTS y del LLM de producción; decidir la atribución.
4. Registrar el agente DMCA si hay usuarios de EE. UU.
5. Implementar el flujo de §6 y la tabla `reportes`; añadir marcado de IA.
6. Preparar la DPIA breve (voz) y el registro de tratamientos.
7. Verificar las leyes **[S]** y **[J]** de este documento contra el texto oficial.
8. Decidir con el abogado: plazo de retención de `aceptaciones` (5 años propuesto), plazos de aviso (15/30 días), qué se considera cambio `sustancial`, texto de la atestación de voz y alcance del disclaimer (§8.2).
9. Leer las sentencias y normas de §14.6 en fuente primaria antes de fiarse de los resúmenes.

## 14. Registro de aceptaciones y política de cambios a los documentos

### 14.1 Registro de aceptaciones (evidencia)

Al abrir la cuenta se presenta el paquete de documentos y, **por cada uno**, se guarda una fila inmutable (`aceptaciones`, 05 §3.21): fecha y hora UTC, versión, **hash SHA-256 del texto exacto mostrado**, idioma, y tipo de acción (`registro`, `reaceptacion`, `voz_subida`, `aviso_enviado`, `aviso_visto`, `efecto_continuidad`...). Documentos del alta: casilla 18+ (`mayoria_edad`), Términos, Contrato de licencia de uso, Política de uso aceptable, Política de contenido y moderación (incorporada por referencia), Política de privacidad, Política de voz y consentimiento, y Cookies (informativo; solo hay cookies esenciales).

- **Sin IP** (decisión previa). *Nota para el abogado:* sin IP ni dispositivo, la prueba de que esa persona aceptó descansa en la sesión autenticada (correo verificado, contraseña, código por correo), la marca de tiempo del servidor, el hash del texto y la cadena de hashes. Es más débil que con IP; si se exige, se añade `ip_hash` con migración (05 §3.21).
- **Integridad:** colección append-only por permisos, cadena de hashes por usuario y servidor que rechaza registros que no traigan la versión vigente exacta (06 ACE-01..04). La firma Ed25519 y el ancla diaria son opcionales (Post).
- **Acceso del usuario:** historial y **constancia** en texto y PDF (04 §6.2) y exportación dentro del derecho de acceso (05 §9.2.7).
- **Retención:** vida de la cuenta + **5 años tras el cierre** [J]. Justificación: defensa de reclamaciones (RGPD art. 17.3.e; interés legítimo art. 6.1.f) y plazos de prescripción habituales de 3-6 años en la UE y el RU y 10 años mercantil en México [C]; más tiempo contradice la limitación del plazo de conservación (art. 5.1.e). Tras el cierre solo queda `usuario_id` sin referente, versiones, hashes y fechas.

### 14.2 La propuesta del dueño y mi análisis

**Propuesta:** enviar solo un correo y, pasadas X horas, considerar el cambio leído y aceptado si el usuario sigue usando la plataforma. **Recomendación: implementarla solo para los cambios menores, con plazo de días y no de horas; para los sustanciales, reaceptación por clic.** Las fuentes de búsqueda son mayormente secundarias (blogs de despachos, prensa); no verifiqué las sentencias en su texto [S].

**EE. UU.** Los tribunales están divididos y razonan caso por caso. Se suele exigir aviso razonable y conspicuo de la existencia del cambio y oportunidad de rechazarlo. Un correo no probado, o que se queda en "el éter del correo", falló en *Sifuentes v. Dropbox* (N. D. Cal. 2022): el tribunal consideró que el aviso y el "uso continuado" eran apenas una oferta de modificar el contrato, y que Dropbox ni siquiera probó el envío [S]. Una cláusula que permite cambiar los términos sin aviso ha dejado sin efecto el acuerdo en casos como *Zappos* (D. Nev. 2012) [S]; en *Berman v. Freedom Financial* (9.º Cir. 2022) se dice que los tribunales son reacios al *browsewrap* porque los usuarios no saben que se ofrecen términos [S]; hay fallos que sí aplicaron el uso continuado (p. ej. *Miracle-Pond v. Shutterfly*, N. D. Ill. 2020) cuando el usuario aceptó una cláusula de modificación y hubo aviso claro [S]. Un comentario de despacho sobre *Alkutkar v. Bumble* señala que los tribunales prefieren cada vez más el consentimiento activo para términos actualizados [S]. **Ninguna fuente respalda un plazo de horas**: la prueba de que el usuario vio el aviso y tuvo tiempo real de decidir es lo que pesa.

**UE.** Directiva 93/13/CEE sobre cláusulas abusivas (anexo 1, letras j y k [S]): es sospechosa la cláusula que permite al profesional modificar unilateralmente las condiciones **sin motivo válido recogido en el contrato**; las prácticas aceptables suelen exigir motivo, aviso razonable y **derecho a resolver el contrato** [C; el TJUE ha aplicado esa lógica a cambios de precio, p. ej. C-92/11 RWE Vertrieb, resultado no leído en fuente primaria, S]. Para servicios digitales, la Directiva 2019/770 (art. 19) permite modificar el servicio con motivo válido, aviso claro y, si el cambio afecta negativamente de modo más que menor, **aviso razonable en soporte duradero y derecho a resolver gratis en 30 días** [C]. RGPD: **el silencio o la inactividad no son consentimiento** (considerando 32 y art. 7 [C]); lo que se basa en consentimiento (la voz, posible dato biométrico) exige nuevo consentimiento activo si cambia el tratamiento. Los cambios a la política de privacidad son un deber de **información** (arts. 13-14), no de consentimiento, salvo que cambien finalidades que requieran consentimiento.

**México.** La LFPC regula los contratos de adhesión (arts. 85-90): no pueden imponer obligaciones desproporcionadas o contrarias a la ley, y la Secretaría puede exigir registro previo ante la PROFECO en ciertos casos (art. 86) [S]. Orientación de la PROFECO (resumida por prensa, no leída en fuente primaria): se pueden actualizar términos, pero deben comunicarse con claridad y permitir rechazarlos; un cambio sorpresivo sin aviso carece de validez [S]. No pude verificar el texto del art. 86 Bis ni la NOM-247-SE-2021 [no verificado]. La LFPDPPP exige nuevo aviso de privacidad y, si cambian finalidades que requieren consentimiento, nuevo consentimiento [C]; confirmar contra la ley de 2025 [J].

**Conclusión honesta:** (1) La aceptación por uso continuado es **defendible** para cambios menores, claramente informados, con plazo real y derecho a salir; (2) es **débil o inválida** para cambios sustanciales, y **no sirve** para consentimientos de voz o datos; (3) un correo no prueba que el usuario lo leyó (correo en spam, rebote, buzón abandonado), por lo que se necesitan **dos canales** (correo + banner en la app) y registro de envío y de primera visualización; (4) "X horas" no tiene respaldo: un plazo corto es el argumento más fácil para sostener que no hubo oportunidad real de decidir y que la cláusula es abusiva.

### 14.3 Política recomendada

**Tipos de cambio.** *Menor*: corrección de erratas, aclaraciones sin cambio de efecto, datos de contacto, cambios que mejoran la situación del usuario, ajustes exigidos por ley sin nuevas obligaciones para él. *Sustancial*: precios o límites, licencia y propiedad de resultados, responsabilidad, ley aplicable o tribunales, nuevos tratamientos o finalidades, nuevos encargados o transferencias, retención, reglas de uso aceptable más estrictas. *Siempre con clic*, aunque parezcan pequeños: **todo cambio que afecte la voz, los datos personales o los derechos del usuario** (la clasificación la obliga el dominio, 05 §3.20).

| | Menor | Sustancial (o que afecte voz, datos o derechos) |
|---|---|---|
| **Mínimo seguro** | Correo + banner **15 días** antes; uso continuado = aceptación; registro de envío y de primera visualización | Correo + banner **15 días** antes y **reaceptación con clic** al entrar en vigor; modo restringido hasta aceptar |
| **Ideal (por defecto del diseño)** | Igual, 15 días | **30 días** de aviso, recordatorio a mitad de plazo y a 7 días, resumen de cambios (no solo el texto completo), reaceptación con clic |
| **Propuesta del dueño** | Aceptable solo si el plazo es de días, no de horas | **No recomendada** (horas, sin clic) |
| **Excepción** | | Obligación legal o seguridad inmediata: entrada en vigor inmediata con aviso simultáneo, sesión elevada, motivo registrado y el menor alcance posible |

Reglas comunes:
1. **Aviso por correo y banner en la app** (el correo puede rebotar o ignorarse). El correo es de un solo tipo (`aviso_legal`), sin enlace de aceptación ni de acceso (anti-phishing, 06 COR-08): lleva resumen, fecha de entrada en vigor y enlace a la página pública del cambio. El plazo de cada usuario cuenta **desde que se envió su correo** (no desde que se programó la campaña).
2. **Registro de evidencia:** `aviso_enviado` (con identificador del mensaje del proveedor), `aviso_rebotado`, `aviso_visto` (primera sesión posterior o banner), y `reaceptacion` o `efecto_continuidad` según el caso, cada uno con versión y hash.
3. **Fecha de entrada en vigor visible** en el correo, el banner, la página pública y la propia política.
4. **Derecho a cancelar y borrar antes de la entrada en vigor, sin penalización:** el usuario puede seguir con la versión anterior hasta esa fecha, exportar sus datos y cerrar la cuenta con borrado inmediato opcional. [J: reembolso proporcional si hay pagos].
5. **Si no hay clic tras la entrada en vigor** (sustancial): modo restringido, no borrado: puede entrar, exportar, descargar y borrar; no puede generar ni usar voces. La inactividad sigue las reglas ordinarias de retención.
6. **Cambios críticos de voz:** nunca tácitos; si el usuario no reacepta, las voces siguen almacenadas pero inutilizables hasta que acepte o venzan sus 180 días.
7. **Agrupar** cambios cercanos en un solo aviso (fatiga y presupuesto de correo, doc 10 §4.4).
8. **Comprobación contra proveedores y modelos:** un cambio causado por una licencia de modelo o proveedor se clasifica por su efecto en el usuario, no por su origen.

### 14.4 Texto de la cláusula de cambios y límites del diseño

La cláusula está en los Términos (§14) y se reproduce en los demás borradores: aviso con 15 días (menor) o 30 (sustancial) por correo y en la app, reaceptación con clic para los sustanciales y los que afecten voz, datos o derechos, y derecho a cerrar y borrar. Límite honesto: **ningún diseño garantiza que un tribunal acepte un cambio sin clic**; lo que sí hace este diseño es dar la mejor evidencia posible (envío, visualización, hash) y limitar la aceptación tácita a lo que menos riesgo tiene. Volumen y presupuesto de correo: doc 10 §4.3-4.4 (tipo `aviso_legal`, prioridad baja, goteo, tope diario).

### 14.5 Impacto en otros documentos

04 §6.2 (grupo Legal, puertos), 05 §3.20-3.22, 06 §4.20 (ACE-01..09) y COR-08, 10 §4.3-4.4 (presupuesto de correo), `docs/legal/` (cláusulas de cambios y textos de atestación) y 07 (front, lo actualiza otro agente).

### 14.6 Fuentes de §14 y de §8.2 (consultadas el 2026-11-17; secundarias, sin verificar la sentencia o norma primaria)

- Take Note! Your Clickwrap Agreement Amendments May Be Unenforceable: https://www.delawareinc.com/blog/clickwrap-agreement-amendments/
- Do Amendments To Terms Of Service Require Affirmative Consent? (Frankfurt Kurnit): https://fkks.com/news/do-amendments-to-terms-of-service-require-affirmative-consent
- Effect of change-of-terms provisions on the enforceability of online terms of use (Mondaq): https://www.mondaq.com/unitedstates/class-actions/1059692/effect-of-change-of-terms-provisions-on-the-enforceability-of-online-terms-of-use-recent-developments
- Alkutkar v. Bumble: securing active consent for updated terms (Polsinelli): https://www.polsinelli.com/publications/alkutkar-v-bumble-securing-active-consent-for-updated-terms-of-service
- Directiva 93/13/CEE, anexo (legislation.gov.uk, texto adoptado): https://www.legislation.gov.uk/eudr/1993/13/adopted ; Comisión Europea, página de la Directiva: https://commission.europa.eu/law/law-topic/consumer-protection-law/consumer-contract-law/unfair-contract-terms-directive_el ; TJUE C-92/11: https://inenuitvoer.sdu.nl/content/CELEX-62011CJ0092-ENG
- LFPC arts. 85 y 86: https://mley.mx/LFPC/articulo/85/ y https://mley.mx/LFPC/articulo/86/ ; Profeco sobre cláusulas abusivas (prensa): https://www.elimparcial.com/dinero/2026/03/04/profeco-alerta-sobre-clausulas-abusivas-en-compras-por-internet-como-identificarlas-y-que-hacer-si-afectan-tus-derechos/
- Sin fuente consultada (conocimiento previo [C], verificar): Directiva 2019/770 art. 19, RGPD considerando 32 y arts. 5, 6, 7, 9, 13-14, 17.3.e, AI Act art. 50, DSA arts. 6 y 16, Tennessee ELVIS Act, LO 1/1982.
