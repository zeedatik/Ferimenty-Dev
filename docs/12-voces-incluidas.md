# 12. Voces incluidas gratis (1 masculina + 1 femenina)

Estado: borrador de fase 2 (investigación del 2026-11-17 sobre Pocket TTS y Kokoro). **Decisión vigente desde el contrato v14 (2026-11-25): Qwen3-TTS**, ver la actualización de abajo; las secciones 2 a 8 describen la investigación original, no el producto actual. Alcance: solo documentación; no modifica los docs 01-11.

Decisión del dueño: ofrecer 2 voces incluidas y gratis (una masculina y una femenina), naturales y de uso libre (uso comercial y redistribución de las salidas), para quien no quiera subir su propia voz. La voz propia se sigue clonando desde ~30 s con un TTS ligero (candidato Pocket TTS de Kyutai; el modelo aún no está confirmado, ver 03 §2.4).

> **Actualización 2026-11-25 (contrato v14).** El dueño decidió sustituir `say`/eSpeak por Qwen3-TTS (Apache-2.0). Las dos voces incluidas son «Lucía» (femenina) y «Mateo» (masculina), español de México, **diseñadas** con Qwen3-TTS VoiceDesign (no copian a nadie ni usan corpus GPL); la voz propia se replica con el modelo Base. Pocket TTS y Kokoro quedan como alternativas no usadas. Decisión, medidas y atribución: [VOZ-QWEN-TTS](contratos/VOZ-QWEN-TTS.md). Atribución para «Créditos y licencias»: Qwen3-TTS © Alibaba Qwen (Apache-2.0); conversión MLX de `mlx-community` (Apache-2.0); `mlx` y `mlx-audio` (MIT). Pendiente: la prueba auditiva A/B de §6 con estas voces.

Marcas: **[V]** verificado en fuente primaria (ficha o README oficial leído en esta sesión); **[S]** secundario (blog, espejo, agregador o inferencia); **[P]** pendiente de comprobar antes de producción.

## Catálogo de respaldo en macOS

El backend ofrece hasta cinco voces de macOS para español, si están instaladas. El orden es Paulina, Mónica, Eddy, Reed y Shelley. Para una voz con varias regiones se prioriza español de México. Es una selección editorial, ya que el catálogo carece de métricas de popularidad. El selector conserva Lucía y Mateo de Qwen y las voces propias. El adaptador usa la voz predeterminada del idioma si una referencia anterior dejó de ofrecerse.

## Resumen ejecutivo

1. No hay hoy, verificado, un par masculino+femenino en español que sea a la vez natural, de licencia limpia y cuya cadena de datos esté documentada. Lo más cercano es la voz oficial `lola` de Pocket TTS (femenina, español) y las voces derivadas de Kokoro (`ef_dora`, `em_alex`, `em_santa`).
2. La licencia de los **pesos** de Pocket TTS es CC BY 4.0 [V] (ficha `kyutai/pocket-tts`: "License: cc-by-4.0"); el **código** es MIT [V]. Esto resuelve el conflicto abierto del doc 03 §2.4: no es MIT para los pesos. Permite uso comercial con atribución.
3. Las voces preincluidas de Pocket **no tienen licencia individual publicada para `lola`** [V: el README oficial solo remite a `kyutai/tts-voices`, y esa página no menciona `lola`, ni Common Voice, ni CML-TTS español]. Por tanto no se puede incluir `lola` como voz gratuita sin confirmación escrita de Kyutai [P].
4. Ruta recomendada: **generar nuestras propias voces sintéticas** (audio de referencia producido con un TTS de licencia permisiva, y embeddings calculados por nosotros con Pocket TTS), y en paralelo pedir a Kyutai la confirmación de `lola`. Si la calidad en español no pasa la prueba auditiva (§6), caer a la ruta de **voluntarios con contrato de cesión** (§2.5).

## 1. Idiomas objetivo y criterios de selección

### 1.1 Idiomas

- **Español primero** (MVP). Variante neutra/latinoamericana preferida; el español de España es aceptable si suena natural. Pocket TTS acepta español [V] (README: "english, french, german, portuguese, italian, spanish, dutch"; la ficha de HF lista seis sin neerlandés; contar solo los seis de la ficha como seguros).
- **Inglés** como segunda fase: Pocket tiene 21 voces en inglés [V, README], pero las licencias individuales varían (§2.1). Proponemos 1 voz masculina y 1 femenina en inglés solo si el producto abre mercado en inglés; no bloquea el MVP.
- Cada paquete de idioma es un modelo distinto y los embeddings de voz **no son intercambiables entre idiomas** [V, ficha `pocket-tts-kokoro-voices`]. Por idioma ofrecido hay que empaquetar su modelo (ver §3).

### 1.2 Criterios (ordenados por peso)

| # | Criterio | Regla de aceptación |
|---|---|---|
| 1 | Licencia | Pesos y voz con licencia que permita uso comercial y redistribución de las salidas (CC0, CC BY, MIT, Apache-2.0, dominio público). Excluir CC BY-NC, CC BY-SA si obliga a licenciar la salida igual, CPML, y datos con licencia no declarada |
| 2 | Procedencia | Cadena documentada hasta el dato de origen (quién grabó, bajo qué licencia, consentimiento). Sin procedencia clara = descartada |
| 3 | Sin parecido a persona real identificable | Preferir voces sintéticas o de voluntarios con cesión firmada; evitar voces de locutores reconocibles, famosos, personajes (p. ej. `degaulle-2.wav` está descartada por ser una persona real identificable) |
| 4 | Naturalidad | MOS interno >= 3,8/5 en la prueba de §6 y sin fallos de pronunciación en un guion de prueba |
| 5 | Compatibilidad | Funciona con el TTS elegido tras el puerto `SpeechSynthesizer`; reproducible con la misma versión del modelo |
| 6 | Atribución | Viable en la UI y en créditos (CC BY exige atribución) |
| 7 | Tamaño | <= ~6 MB por voz (embedding) o <= ~2 MB (WAV de referencia); carga bajo demanda |
| 8 | Estabilidad | Que no termine frases con artefactos (Kokoro-es mostró cortes con `;` en prompts largos, ver §2.2) |

## 2. Candidatos

### 2.1 Voces preincluidas oficiales de Pocket TTS (Kyutai)

Fuente: [github.com/kyutai-labs/pocket-tts](https://github.com/kyutai-labs/pocket-tts) [V], [huggingface.co/kyutai/pocket-tts](https://huggingface.co/kyutai/pocket-tts) [V], [huggingface.co/kyutai/tts-voices](https://huggingface.co/kyutai/tts-voices) [V].

- Licencia de los pesos: CC BY 4.0 [V]. Código: MIT [V]. Acceso a los archivos con aceptación de condiciones en HF [V].
- Uso prohibido: ilegal, dañino o fraudulento; ejemplos: clonar una voz sin "explicit and lawful consent" y desinformación [V]. Nuestro uso (voces propias y voces sintéticas) es compatible; trasladarlo a términos de uso.
- Las voces preincluidas son embeddings precalculados con los pesos oficiales y solo funcionan con los modelos oficiales [V].
- Licencias por carpeta de `tts-voices` [V]:

| Carpeta | Licencia | ¿Usable gratis y comercial? |
|---|---|---|
| `voice-donations/` (228 voluntarios) | CC0 | Sí |
| `voice-zero/` (LibriVox seleccionadas) | CC0 | Sí |
| `vctk/` | CC BY 4.0 | Sí, con atribución |
| `alba-mackenna/` | CC BY 4.0 | Sí, con atribución |
| `cml-tts/fr/` | CC BY 4.0 | Sí (francés) |
| `expresso/`, `ears/` | CC BY-NC 4.0 | **No** |
| `unmute-prod-website/` | Mixta (CC0 propias, algunas NC, una "probablemente dominio público") | Solo las marcadas CC0 explícitamente; excluir `degaulle-2.wav` |

- Voz en español: `lola` (voz por defecto del paquete español) [V que existe y es la por defecto; README la enlaza a una fuente de Common Voice en español, según la lectura del README, pero la página de licencias no la lista: **[P] procedencia y licencia sin confirmar**]. Género no documentado: confirmar escuchando [P]. Masculina en español: no hay ninguna oficial (las otras masculinas son `giovanni` it, `juergen` de, `rafael` pt, `estelle` fr es femenina).
- Voces `cosette` y `jean`: CC BY-NC 4.0 [S, espejo `macolomb`]: **excluir**. Un espejo GGUF ya las omite por esa razón.

Conclusión: en Pocket, las voces en inglés de carpetas CC0/CC BY son utilizables si identificamos cuáles; para español solo existe `lola` y su licencia está sin confirmar. Acción: escribir a Kyutai (o abrir un issue en `kyutai-labs/pocket-tts`) pidiendo la licencia y procedencia de `lola` [P].

### 2.2 Voces derivadas de Kokoro-82M para el paquete español de Pocket

Fuente: [huggingface.co/lineofflight/pocket-tts-kokoro-voices](https://huggingface.co/lineofflight/pocket-tts-kokoro-voices) [V para lo que declara su ficha], [huggingface.co/hexgrad/Kokoro-82M](https://huggingface.co/hexgrad/Kokoro-82M) [V].

- Kokoro-82M: Apache-2.0 en pesos y voicepacks [V]. Entrenado "exclusivamente" con audio de licencia permisiva o sin copyright: dominio público, Apache/MIT y audio sintético de TTS cerrados de grandes proveedores; no se usaron TTS abiertos ni clones [V]. Conjuntos CC BY usados en v1.0: Koniwa `tnc` (CC BY 3.0) y SIWIS (CC BY 4.0, aplica solo a `ff_siwis`) [V].
- Voces españolas de Kokoro: `ef_dora` (femenina), `em_alex` y `em_santa` (masculinas) [V, VOICES.md y ficha]. Sin calificación de calidad publicada [V]; Kokoro indica que una calificación ausente/baja suele significar pocos datos o de mala calidad.
- El proyecto `lineofflight` ofrece estados de Pocket (5-6 MB cada uno, 101-127 posiciones) generados con salidas de Kokoro; ficha: licencia Kokoro Apache-2.0 y estados con Pocket CC BY 4.0 [V]. Detalle importante: los estados se construyeron con "pesos de clonación de Kyutai, que tienen acceso restringido" [V]. Es un tercero; **no depender de un repo de terceros**: reproducir el proceso nosotros mismos.
- Riesgos específicos [S/P]:
  - Los datos de entrenamiento de las voces españolas de Kokoro no están detallados; parte del audio es "sintético de TTS cerrados", cuyos términos de servicio podrían restringir entrenar modelos competidores (riesgo legal bajo-medio, no verificado) [P].
  - Con prompts de más de 20 s el modelo español de Pocket termina frases en punto y coma; el autor usa 10 s (tramo 8,1-10,0 s) [V]. Ajustar.
  - Calidad en español no evaluada formalmente [P].
- Ventaja clave: son **voces sintéticas sin persona real detrás**, así que el criterio 3 (sin parecido a persona real identificable) se cumple por construcción, y la salida de Kokoro no impone atribución más allá de Apache-2.0 (se recomienda atribuir igual).

### 2.3 Otros TTS ligeros o voces de proyectos abiertos

| Opción | Licencia | Estado de verificación | Comentario |
|---|---|---|---|
| Kokoro-82M (usar directamente como TTS sin clonación) | Apache-2.0 [V] | Español: `ef_dora`, `em_alex`, `em_santa` [V que existen] | Es ya un TTS de 82M sin clonación y de gran calidad en inglés; en español sin calificación. Se puede usar como adaptador `SpeechSynthesizer` para las voces incluidas y dejar Pocket solo para clonar; ver §3.4 |
| Piper (voces `es_ES-davefx`, `carlfm`, `sharvard`; `es_MX-ald`, `claude`) | Muy variable: MIT, CC0 y CC BY 3.0 según fuentes [S]; un análisis señala linaje de la voz Lessac (no comercial) en algunos finos ajustes [S] | **No verificado por voz** | Naturalidad inferior a Pocket/Kokoro (más "robótica"); cada voz requiere leer su tarjeta y el dataset de origen. Solo como alternativa de último recurso [P] |
| Coqui XTTS-v2 | CPML (no comercial) [V, doc 03] | Descartada | Ya descartada en 03 |
| F5-TTS | CC BY-NC [V, doc 03] | Descartada | Ya descartada en 03 |
| Chatterbox / Qwen3-TTS 0.6B | Ver 03 §2.4 | Pensados para GPU | Mayor calidad; opción si se acepta GPU para las voces incluidas |

### 2.4 Datasets de voz libres (para el audio de referencia o para grabar voces)

| Dataset | Licencia | Estado | Uso para nosotros |
|---|---|---|---|
| Common Voice (es) | CC0; los términos de descarga prohíben identificar hablantes y redistribuir el dataset [S, blog de proveedor] | [P] leer términos de Mozilla | Calidad de micrófonos muy heterogénea; no es una buena base de voz "de producto". Redistribuir un embedding derivado de un voluntario identificable exige análisis legal |
| CML-TTS (es) | CC BY 4.0 [S: OpenSLR SLR146 vía búsqueda; la carpeta `cml-tts/fr` de Kyutai lo confirma para francés [V]] | Audio de LibriVox | Necesita atribución. Es audio de lectores reales de audiolibros: riesgo de parecido a persona real identificable (criterio 3) |
| LibriVox (dominio público) | Dominio público en EE. UU. [S] | [P] | Lectores reales con nombre público; riesgo de parecido. Usar solo si se obtiene aceptación del lector |
| OpenSLR voces latinoamericanas (es: Argentina, Chile, Colombia, Perú, Puerto Rico, Venezuela) | CC BY-SA 4.0 [S, Kaggle] | [P] leer OpenSLR original | ShareAlike: posible obligación de licenciar derivados igual; evitar |
| M-AILABS | No se pudo verificar [S] | [P] | Sin evidencia de la licencia actual; descartar hasta verificar |
| Multilingual LibriSpeech (es) | CC BY 4.0 [S, proveedor] | [P] | Lectores reales de audiolibros; mismo riesgo de parecido |
| EARS, Expresso | CC BY-NC 4.0 [V] | Descartados | No comercial |

### 2.5 Rutas propias (las más seguras legalmente)

**A. Voces sintéticas propias (recomendada para el MVP).** Generar con un TTS permisivo (Kokoro Apache-2.0) un audio de referencia de 10 s (cinco frases con pausas de 0,4 s, como hace `lineofflight`), y calcular **nosotros** el embedding con Pocket (`get_state_for_audio_prompt` + `export_model_state`, [V] README). Variantes para alejar el parecido de cualquier voz publicada: mezclar/ajustar (velocidad, tono) o usar un **voice-mix** de Kokoro (mezcla de voicepacks) para obtener un timbre que no coincida con un voicepack publicado [P: confirmar que Apache-2.0 permite derivar mezclas; lo permite en principio]. Pros: sin persona real, licencia clara de las salidas (Apache-2.0 + CC BY 4.0), coste cero. Contras: depende de la calidad del español de Kokoro [P], procedencia parcial de sus datos.

**B. Voluntarios con contrato de cesión (plan de contingencia o mejora).** Contratar o convocar 2 voluntarios (1 hombre, 1 mujer, mayores de edad) para grabar ~30 min en estudio o con micrófono decente; **contrato de cesión** que cubra: uso comercial en Ferimenty, uso para clonación/síntesis, redistribución de las salidas, ámbito mundial, duración indefinida, derecho de retirada futura (con plazo razonable), compensación, no uso para suplantación, y consentimiento biométrico/GDPR art. 9. Revisar con abogado. Pros: naturalidad real y control total; contras: coste, gestión de la revocación (si el titular se retira, las voces ya publicadas deben retirarse del catálogo; los videos ya generados siguen su regla de retención de 21 días).

**C. Voz de la propia empresa/dueño.** Equivalente a B con el dueño como titular; trazable y sin coste. Parecido a persona real, pero con consentimiento propio.

## 3. Empaquetado y arquitectura

### 3.1 Qué se empaqueta

| Artefacto | Contenido | Tamaño estimado |
|---|---|---|
| Modelo Pocket TTS (paquete español) | Pesos del modelo en el idioma | ~200 MB (versión CPU con dependencias) y ~300 MB citados por el dueño [E]; el tamaño real se mide con los exports ONNX de 03 |
| Embedding de voz incluida (`.safetensors`) | Estado KV precalculado con el audio de referencia | **5-6 MB** por voz [V, ficha `lineofflight`] (12 MB si es un estado de más posiciones) |
| WAV de referencia (origen del embedding) | 10 s mono 24 kHz PCM16 | ~0,5 MB; se guarda en el repo de activos para poder regenerar el embedding al cambiar de versión del modelo |
| Muestra de audio para la UI (10 s) | MP3/Opus de 10 s de una frase fija | ~80-150 KB por voz |
| Metadatos legales (`LICENSE-voz.txt`) | Licencia, fuente, atribución | < 5 KB |

Total para 2 voces + 2 alternativas: ~25 MB de embeddings + muestras. Total con el modelo ~230-330 MB.

### 3.2 Carga bajo demanda y caché

- Los embeddings **no** van dentro de la imagen Docker del worker: se publican como activos versionados en el almacenamiento de objetos (puerto `ArtifactStore`/`ObjectStore`), con hash SHA-256 en el manifiesto.
- El worker `tts` descarga el embedding de la voz pedida **la primera vez**, lo guarda en un directorio de caché local de solo lectura (`/var/cache/ferimenty/voces-incluidas/<id>@<version-modelo>.safetensors`) y lo reutiliza. El patrón es idéntico al del embedding de voz de usuario (03 §2.4: "calcular una vez y cachear"), pero compartido por todos los usuarios (la voz incluida no es dato personal).
- La clave de caché incluye la **versión del modelo**: si se cambia de Pocket 100M a otro modelo o de paquete de idioma, los embeddings se regeneran desde el WAV de referencia (job de mantenimiento) porque los estados solo funcionan con el modelo con el que se crearon [V].
- Carga ~ rápida: `get_state_for_audio_prompt` acepta el `.safetensors` y solo lee la caché KV del disco [V].

### 3.3 Compatibilidad con el catálogo `voces` (doc 05)

El doc 05 hoy tiene `voces_referencia` (muestras del usuario, sensibles) y `proyectos.voz_id` (`null` = voz por defecto del sistema). Cambio **aplicado en el doc 05 §3.10** (2026-11-17; la colección conserva el nombre físico `voces_referencia` y contiene ambos tipos):

| Campo | Tipo | Voz propia | Voz incluida |
|---|---|---|---|
| `tipo` | `incluida` \| `propia` | `propia` | `incluida` |
| `propietario_id` | ObjectId? | usuario | `null` |
| `consentimiento` | objeto | obligatorio (fecha, versión de texto, hash de la muestra; sin IP) | **no aplica** (`null`) |
| `caduca_en` | Date? | 180 días tras el último uso (VOZ-05) | **no aplica** (`null`); sin recolector de caducidad |
| `genero` | `masculina` \| `femenina` \| `neutra` | opcional | obligatorio |
| `idioma` | string | detectado | obligatorio (`es`, `en`) |
| `modelo_tts` / `modelo_version` | string | versión del modelo con el que se calculó el embedding | idem; indica compatibilidad |
| `asset_embedding_id`, `asset_muestra_ui_id` | ObjectId | embedding derivado (borrable) | activo del sistema (no se borra con ninguna cuenta) |
| `licencia`, `fuente`, `atribucion_texto`, `requiere_atribucion` | string/bool | n/a | obligatorios (§4) |
| `activa` | bool | n/a | permite retirar una voz incluida sin borrar histórico |

Reglas: el recolector de borrado de voces (VOZ-05) y la saga de borrado de cuenta (05 §9) **filtran por `tipo = propia`**; las voces incluidas nunca se borran con una cuenta. El límite de 3 voces por cuenta (VOZ-08) cuenta solo las `propia`. `proyectos.voz_id = null` pasa a significar "voz incluida por defecto de `ajustes`" (`ajustes.voz_por_defecto_id`). Las reglas de aislamiento AZ-01 (todo recurso con `owner_id`) deben exceptuar las voces `incluida` (lectura pública autenticada, escritura solo admin). El admin **no** puede escuchar voces propias (MOD-03), pero sí gestiona las incluidas.

### 3.4 Puerto `SpeechSynthesizer`

- `VozRef` pasa a ser un enum `Incluida(id) | Propia(id)`; el adaptador resuelve ambos a un embedding (y, si el TTS no soporta embedding, a un WAV de referencia).
- Se mantiene un solo adaptador `ferimenty-ai-adapter-tts-pocket` para ambos tipos, lo que garantiza que la voz incluida sea una vista previa fiel de lo que haría una voz clonada.
- **Alternativa de arquitectura**: dado que Kokoro es Apache-2.0 y habla sin clonación, las voces incluidas podrían servirse por el adaptador `tts-http` con Kokoro como sidecar. Es más simple y rápido, pero implica dos motores (dos modelos que mantener y dos comportamientos de prosodia/ritmo) y que la calidad de la voz clonada difiera claramente de la incluida. Recomendación: **un solo motor (Pocket)** con embeddings de voz sintética precalculados por nosotros (ruta §2.5-A).
- Silencio para texto vacío y marcado de metadatos SIN-01/SIN-02 aplican igual a ambas.

## 4. Atribución y textos legales

Aplica sin importar la voz elegida:

1. **Modelo Pocket TTS (CC BY 4.0, [V])**: atribución obligatoria: nombre del autor (Kyutai), enlace a la licencia, indicación de si se modificó. Texto sugerido para la página "Créditos y licencias" (y en `LICENSES` del paquete local, doc 11): "Síntesis de voz: Pocket TTS, de Kyutai, licencia CC BY 4.0 (https://creativecommons.org/licenses/by/4.0/). Código MIT. Sin modificaciones de pesos."
2. **Voz derivada de Kokoro**: texto sugerido: "Voz sintética generada con Kokoro-82M (Apache-2.0, hexgrad) y procesada con Pocket TTS (CC BY 4.0, Kyutai)". Incluir copia de Apache-2.0 y el aviso `NOTICE` si existe.
3. **Voz de dataset CC BY** (VCTK, alba-mackenna, CML-TTS): nombre del dataset, autores, licencia, enlace y "se han realizado cambios (síntesis neuronal)". Evitarlo si se puede: obliga a una atribución por voz.
4. **Voz CC0**: no exige atribución; se agrega igual por transparencia.
5. **Términos de uso (doc 09 / `legal/`)**: añadir que las voces incluidas son sintéticas o cedidas, que no se pueden usar para suplantar a ninguna persona, y heredar la cláusula de uso prohibido de Kyutai (clonar sin consentimiento, desinformación, fraude). La **salida** (audio/video) pertenece al usuario, con las condiciones de la política de voz §6 (aviso de contenido generado por IA).
6. **Rótulo "Generado con IA" y metadatos** (SIN-01/SIN-02): igual que para voces propias; el metadato `tts_voice_type=included` y el nombre de la voz son útiles y no contienen datos personales.
7. **Si se usan voluntarios (§2.5-B)**: contrato de cesión; texto en créditos solo si el voluntario lo acepta (puede ser anónimo).
8. Revisión de abogado: licencia de `lola` (si se usa), términos de los TTS cerrados detrás de los datos sintéticos de Kokoro, y compatibilidad de la atribución CC BY con un video exportado (la atribución puede ir en la página de créditos y en los metadatos; confirmar que no hay que ponerla dentro del video).

## 5. Presentación en el front

- Pantalla "Voz" del proyecto (doc 07): dos tarjetas destacadas "Voz Ferimenty 1 (femenina)" y "Voz Ferimenty 2 (masculina)" y, debajo, "Usar mi propia voz" (subida con consentimiento; máximo 3 voces propias).
- Cada tarjeta: nombre, género, idioma, **botón de reproducir una muestra de 10 s** (audio estático, precargado bajo demanda, Opus/MP3 ~100 KB; texto de la muestra: una frase fija de ~25 palabras con variedad fonética en español), etiqueta "Voz sintética incluida", enlace "Licencia y créditos".
- **Selección por defecto**: la voz femenina (o la que gane la prueba A/B de §6) queda preseleccionada para que un usuario nuevo pueda generar su primer video sin subir nada; `ajustes.voz_por_defecto_id` la define. Si el usuario ya tiene voz propia, se preselecciona la última usada.
- Aviso en la tarjeta de voz propia: la voz clonada se parece a una persona real y requiere consentimiento; la incluida no.
- Accesibilidad: botón con `aria-label`, teclado, y transcripción de la frase de muestra visible.

**Estado en el front local (2026-11-23).** El selector de voz del diálogo «Nuevo proyecto» ya tiene un botón «Escuchar» por voz (`GET /api/voces/{id}/preview`, WAV con una frase fija en español, caché en disco). Lo que se escucha son las voces del adaptador activo (`say` en Mac, sidecar HTTP en otros), no las voces incluidas de este documento. «Subir un fragmento para replicar la voz» aparece como «Próximamente»: [diseño](voz-clonacion-diseno.md).

## 6. Verificación auditiva y prueba A/B

**Antes de elegir (selección):**
1. Guion de prueba en español: 12 frases (neutras, preguntas, exclamaciones, cifras, nombres propios, siglas, un párrafo de 60-90 palabras) y 3 textos reales de historias (tono narrativo, tenso, humorístico).
2. Sintetizar con cada candidata y con el mismo texto. Escucha ciega con >= 5 oyentes hispanohablantes (incluyendo 2 de variantes distintas), que puntúen 1-5 en naturalidad, claridad, ritmo, acento y fatiga a los 60 s. Corte: naturalidad media >= 3,8; ninguna palabra mal pronunciada en > 5 % de las frases.
3. Comprobar estabilidad: 20 generaciones del mismo texto con semillas distintas; descartar la voz si > 10 % tiene artefactos (cortes, repetición, `;` al final como el problema citado para prompts largos).
4. Comprobación de parecido: escucha y búsqueda inversa informal para ver si recuerda a un locutor o famoso (criterio 3); si hay una voz de dataset real, comparar con otros miembros del dataset.
5. Medir velocidad en CPU (factor de tiempo real) y memoria con el empaquetado de §3.

**A/B contra voz clonada (calidad relativa):**
- Clonar 3 voces de prueba con consentimiento (muestras de 30 s, grabadas por el equipo) con el mismo Pocket TTS; sintetizar el guion de prueba con la incluida y con la clonada.
- Prueba ABX/MOS con 8-10 oyentes: ¿cuál suena mejor?, ¿se nota que es sintética?; objetivo: **la voz incluida no debe ser peor que la media de las clonadas** (si lo es, la voz incluida ofrece una experiencia inferior y empuja a subir voz propia sin motivo de producto).
- Objetivos de producto: que el 70 % de los oyentes califique la incluida como "aceptable o mejor" para narrar un video de 60 s.
- Repetir la prueba tras cada cambio de modelo o de versión del paquete de idioma, y guardar los resultados (anonimizados) con la versión de modelo en el repo de pruebas (doc 08).

## 7. Riesgos

| # | Riesgo | Prob./Impacto | Mitigación |
|---|---|---|---|
| 1 | La licencia de `lola` no está confirmada (README y página de licencias no la documentan) | Alta / Alto | No incluir `lola` hasta tener confirmación escrita de Kyutai; ruta sintética propia |
| 2 | Los pesos de clonación de Pocket tienen acceso restringido por aceptación de condiciones (HF); un tercero ya lo menciona como "acceso restringido" | Media / Medio | Guardar copia de la licencia y de la aceptación; incluir el modelo en el repo privado de artefactos; verificar con Kyutai que la redistribución en la imagen Docker está permitida (CC BY 4.0 lo permite, pero la puerta de acceso lo condiciona) |
| 3 | Procedencia parcial de los datos sintéticos de Kokoro (audio de TTS cerrados) | Baja-Media / Medio | Pedir al abogado un criterio; mantener el plan B (voluntarios) |
| 4 | Calidad del español de Kokoro/Pocket insuficiente (sin calificación; cortes de frase con prompts largos) | Media / Alto | Prueba auditiva de §6; prompt de 10 s; ruta voluntarios |
| 5 | Parecido a voz real (datasets de audiolibros, voluntarios) | Baja / Alto | Preferir sintéticas por construcción; búsqueda de parecido; cláusula de retirada |
| 6 | Cambio de versión del modelo invalida los embeddings | Media / Bajo | Guardar WAV de referencia y regenerar; clave de caché con versión |
| 7 | La atribución CC BY queda incumplida en videos exportados | Media / Medio | Página de créditos, metadatos y confirmación legal |
| 8 | Voz incluida retirada (revocación de un voluntario o cambio de licencia) | Baja / Medio | Campo `activa`; plan de reemplazo; no borrar videos ya generados |
| 9 | Dependencia de repos de terceros (`lineofflight`, `macolomb`) | Media / Bajo | Reproducir el proceso nosotros; no depender de espejos |

## 8. Recomendación final

Honestidad sobre el estado: **no hay hoy una voz en español claramente libre, natural y verificada de principio a fin**. Lo que existe son voces oficiales de Pocket sin licencia individual publicada para español (`lola`) y voces Kokoro cuya calidad y procedencia en español no están calificadas. La ruta propuesta es construir nuestras voces con procedencia controlada y verificarlas por oído.

| Género | Principal | Alternativa |
|---|---|---|
| Femenina | Voz sintética propia: referencia de 10 s generada con Kokoro `ef_dora` (Apache-2.0) y embedding calculado por nosotros con el paquete español de Pocket (CC BY 4.0). Atribución: Kokoro + Pocket | `lola` de Pocket **solo si** Kyutai confirma por escrito licencia y procedencia (y el oído la aprueba); si no, voluntaria con contrato de cesión |
| Masculina | Voz sintética propia: referencia generada con Kokoro `em_alex` (o `em_santa`, la que gane en la prueba §6), mismo proceso | Voluntario con contrato de cesión (ruta §2.5-B), grabado en español neutro |

Plan de acción:
1. Escribir a Kyutai (licencia y procedencia de `lola`; redistribución de los pesos en nuestra imagen).
2. Construir las 2 voces principales con el proceso §2.5-A y pasar la prueba de §6 en español.
3. Si la naturalidad en español no llega a 3,8 o hay dudas de procedencia, activar §2.5-B (voluntarios con cesión), que además da la mejor naturalidad.
4. Mientras tanto, lanzar con una sola voz incluida (la que pase la prueba) y la voz propia clonada; la segunda voz no debe bloquear el MVP.
5. Los campos de §3.3 ya están en el doc 05 §3.10 y la política de voz §11 remite a las atribuciones de §4; falta el texto final de atribución tras la prueba auditiva y la revisión del abogado.

## Fuentes

- [Pocket TTS GitHub (kyutai-labs)](https://github.com/kyutai-labs/pocket-tts) [V]
- [kyutai/pocket-tts (HF)](https://huggingface.co/kyutai/pocket-tts) [V]
- [kyutai/tts-voices (HF)](https://huggingface.co/kyutai/tts-voices) [V]
- [lineofflight/pocket-tts-kokoro-voices (HF)](https://huggingface.co/lineofflight/pocket-tts-kokoro-voices) [V de su ficha, tercero]
- [macolomb/pocket-tts-without-voice-cloning (HF)](https://huggingface.co/macolomb/pocket-tts-without-voice-cloning) [S]
- [hexgrad/Kokoro-82M (HF)](https://huggingface.co/hexgrad/Kokoro-82M) y [VOICES.md](https://huggingface.co/hexgrad/Kokoro-82M/raw/main/VOICES.md) [V]
- [CML-TTS (OpenSLR 146)](https://www.openslr.org/146/) [S]
- [Piper voces en español (PiperHub)](https://piperhub.org/voices/) y [reseña de licencias](https://loudness.ai/research/piper-tts-voices-ranked/) [S]
- Docs internos: 01 (§1.2, §3.1 TTS), 03 §2.4, 04 (puerto `SpeechSynthesizer`), 05 (`voces_referencia`, `proyectos.voz_id`), 06 §4.8 (VOZ-01..VOZ-07, SIN-01/SIN-02).

## Catálogo bilingüe

Qwen ofrece Lucía y Mateo para español de México, y Ryan y Aiden para inglés, más Serena usando la capacidad multilingüe del modelo. Configuración fija el idioma inicial de la aplicación y de los proyectos nuevos. En «Nuevo proyecto» se puede elegir otro idioma para el guion, la narración y los subtítulos de ese video. [Origen de las referencias y motor](contratos/VOZ-QWEN-TTS.md#voces-de-inglés).
