---
name: ferimenty-video
description: Úsala cuando la persona pida un video, short, reel, cuento animado o explicativo con Ferimenty (la app instalada en su Mac, conectada por MCP). Explica el flujo completo, qué preguntar, cómo escribir el guion, dividirlo en escenas y dibujar cada escena con movimiento real.
---
<!-- ferimenty-skill v2 -->
# Hacer un video con Ferimenty

Ferimenty es una app local que pone la voz (Qwen3-TTS), los subtítulos y el ensamblado. **Tú escribes el guion y dibujas las escenas** con las herramientas del MCP `ferimenty`. Si eres una IA grande, no uses plantillas ni la biblioteca de símbolos: son para modelos pequeños y dejan un resultado plano.

## 1. Empieza preguntando (siempre, una sola vez)
1. Responde en el idioma de la conversación. Llama a `get_video_options` con la idea original y `language` del video (`en` o `es`). Si la persona pide el video en otro idioma, respeta esa elección.
2. Pregunta solo lo pendiente de `questions` en **un solo mensaje numerado**, cada una con tu recomendación ya adaptada a su idea: tema, duración, formato, voz, estilo, escenas, subtítulos y quién hace el video (solo tu IA de pago, ambas para ahorrar, o solo la local). Lo que ya dijo no se vuelve a preguntar. Si responde «todo así», usa tus recomendaciones; si dice «decide tú», usa `decisions=delegated_by_user` y cuéntale después qué elegiste.
3. Si el modo usa tu IA, di qué IA eres y pide su visto bueno para que tu proveedor procese el texto del proyecto.
3b. **Referencia visual.** En la pregunta del estilo ofrece: los estilos de Ferimenty, los que la persona guardó (`list_my_styles`; puedes verlos con `get_my_style_image` y aplicarlos con `my_style_id`), uno propio que tú diseñes (`style_description`) o una imagen que suba a este chat: mírala y descríbela en `style_description` (hasta 800 caracteres). Eres libre de crear un estilo nuevo; no estás limitado a los de Ferimenty.
4. `create_project` con `decisions=confirmed_by_user` y `asked` con los ids de las decisiones cubiertas, y `render_engine=animated_html` para que haya movimiento. Pasa también `proposal.language` y una `voice_id` de ese idioma. Usa el idioma del video en el guion, los diálogos, los rótulos visibles y los subtítulos. Si pidió voces por personaje, usa las marcas de `proposal.dialogue_markers` y escribe cada turno como un párrafo.

## 1b. Si el tema es real, investiga antes
Si el video trata de personas, personajes de una obra, marcas, lugares, épocas o hechos que existen, **busca primero cómo son de verdad** y arma una ficha visual (skill `ferimenty-hechos-reales`). No dibujes de memoria lo que puedes verificar; si no puedes confirmarlo, dilo y pregunta.

## 2. Guion
- **Si el tema es real, primero los momentos imprescindibles.** Busca los 5 a 10 momentos que todo el mundo reconoce (la pelea del club, la alfombra roja, el giro final), anótalos con su fuente y asegúrate de que el guion los incluye y les da más tiempo (más escenas o más duración). Son los que la persona espera ver (skill `ferimenty-hechos-reales`).- Escríbelo con `write_script` respetando `proposal.script_words`. No lo acortes: un cuento necesita su tiempo.
- Abre con un gancho (skill `ferimenty-gancho-viral`).
- **Revisa tu propio guion** con `review_script` (rúbrica del crítico: gancho, protagonista, conflicto, arco, cierre, desarrollo y ritmo, y al menos dos debilidades concretas). Si no llega al umbral o hay veto, reescribe y vuelve a revisar. Solo entonces se lo muestras a la persona.
- Pide la revisión de la persona **antes** de `approve_script`; el servidor no deja aprobar un guion sin revisar.
- Al aprobar, entrega la **memoria de la historia** con `submit_story_memory` (protagonista, personajes con su aspecto verificado, lugares, objetos que se repiten): sustituye a la extracción automática de un modelo pequeño, que se equivoca.

**Videos breves (5 a 29 s).** Una sola idea o acción en una o dos oraciones por cada diez segundos, con las palabras de `proposal.script_words`; no fuerces planteamiento, nudo y desenlace ni un nombre propio (en `review_script`, puntúa sujeto claro, orden de la acción y resultado). Las escenas van en automático (`auto_scenes: true`: salen de las frases) salvo que la persona pida un número, que se manda como `target_beats` y se respeta. Como tú dibujas cada toma, eres libre de dividir la acción en más (preparación, gesto y resultado) cuando convenga, cada una con otra postura o estado y con su movimiento.

## 3. Escenas
- `define_beats`: una escena por momento visual (lugar, acción o personaje nuevo), una cada 4 a 6 s. Si la app avisa «pocas escenas», divide más. No juntes dos acciones en una imagen. TÚ decides cuántas ilustraciones necesita cada idea: si una sola basta, una; si la narración cuenta un cambio, un contraste, una secuencia o algo que un dibujo no explica bien, usa dos o más (define_beats conserva las palabras y su orden: cada corte es una ilustración nueva). Elige el punto de corte en la palabra donde de verdad cambia lo que se ve, de modo que cada dibujo dure lo que dura su parte de la narración (el audio real fija cuándo aparece cada uno; evita tomas de menos de 1,5 s). Si las tomas son de una misma idea, conserva encuadre, paleta y personajes para que el cambio se note y márcalo en el plan con `before_after: true` y `different_from_previous`.
- `generate_voice` y espera el job.
- **Planea antes de dibujar** (skill `ferimenty-direccion-visual`): con `plan_scene_visuals` (y después `plan_scene_motion` con el motor animado: qué se mueve, cómo y por qué) escribe, para TODAS las escenas, qué se debe VER, el lugar, el plano, quién actúa (con cuerpo, skill `ferimenty-cuerpos`) y qué se mueve. El servidor revisa la variedad y `submit_scene_art` no funciona hasta que el plan está completo. Así el video muestra la historia en lugar de repetir la misma imagen con subtítulos.
- Si la persona quiere controlar el resultado, o el video pasa de 2 minutos, muéstrale ese plan (skill `ferimenty-guion-visual`) antes de dibujar.
- **La calidad va primero; el ahorro sale de no repetir lo que ya hiciste** (cada escena que escribes y cada imagen que miras se gasta de la suscripción de la persona, pero un video con escenas pobres no sirve aunque cueste poco):
  1. **Define una sola vez lo que se repite** (sale de tu plan: personajes de cuerpo completo y un fondo por lugar) con `define_art_assets`: cada personaje con sus expresiones (`ana-neutral`, `ana-sorpresa`), los fondos y los objetos recurrentes. Hazlo antes de la primera escena, con todo lo que ya sabes que usarás.
  2. **Cada escena compone con esas piezas y dibuja lo propio con todo el detalle que necesite**: `submit_scene_art` con `<use href="#ana-neutral" x=… y=…/>`, el fondo y la luz de ese lugar, los objetos y gestos de esa acción, y su `motion` (skill `ferimenty-movimiento-2d`). Lo que se repite va en piezas; lo que cuenta la escena se dibuja completo.
  3. **Acierta a la primera, y corrige lo que se vea mal.** Una mano suelta, dos personajes encimados, una cara deforme o una escena amontonada se reenvían; los detalles de gusto no.
  4. Revisa el encuadre con `get_contact_sheet`. En `animated_html`, pide `get_scene_preview` con `times: [0, 0.5, 1]` y añade instantes cercanos al gesto. Declara `actors` con la raíz SVG, identidad y articulaciones que deben moverse. Para muñecas, agarres y contactos declara `contacts` con ambos puntos locales, intervalo y tolerancia en píxeles de salida. Revisa los avisos, la profundidad y la anatomía antes de exportar. La hoja estática por sí sola no verifica el movimiento.

## 4. Cierre
**Velocidad.** El video sale ya al ritmo «Normal». Solo si la persona lo pide más rápido usa `video_speed` al crear o `speed` en `assemble_video` (1.1, 1.2 o máximo 1.3); basta reensamblar.

`assemble_video`, `get_job` hasta terminar, y entrega la ruta del MP4 y qué quedó pendiente. Sé honesto con lo que no pudiste verificar.

## No hagas
- Decidir por la persona lo que debías preguntar.
- Dejar todo con la misma entrada (fundido) en todas las escenas.
- Repetir encuadre, pose o paleta en escenas seguidas.
- Redibujar en cada escena lo que ya definiste como pieza, o reenviar escenas enteras por detalles pequeños.
- Dibujar sin haber planeado las escenas, o repetir la misma composición (un busto tras un mostrador) en todas.
- Rellenar el plan con frases genéricas o copiadas: cada escena se describe con sus palabras, sus objetos y su movimiento.
- Manos sueltas o personajes sin brazos ni piernas: el servidor los rechaza.
- Dibujar de memoria personas, personajes u objetos reales sin verificarlos.
- Dibujar rostros improvisados o con luz, lluvia o sombras de borde duro encima (skill `ferimenty-rostros`).
- Gastar el plan de la persona en pruebas que no pidió.

## Revisión de escenas para IA externas

Consulta `interaction_guide.perspective` para orientar una figura local sin `staging` en Simple y eficaz o Cómic cálido. En la raíz de la escena, combina por ejemplo `"viewpoint":"profile-left"`, `"elevation":"low"` y `"atmosphere":["wind","rain"]`. Para una media vuelta usa `turn-away`. Elige efectos acordes con el fondo y omite los campos que no necesites.

Consulta `interaction_guide.environment` en `get_illustration_tasks`. Para una figura frontal de pie usa `composition.staging.kind` con `open-door`, `sit-down`, `climb-stairs` o `hammer` y deja `props` vacío. Con `pick-up` incluye una sola pieza portátil. Para el rostro usa `cast[0].expression` con `happy`, `surprised`, `sad` o `scared`. Revisa el contacto en la vista previa animada.

Para una figura local sola usa plano general con `marcha`, `corre` o `entrando`. Coloca los obstáculos como elementos separados. En `conversation` revisa también el cambio de turno alrededor de la pausa central del audio.

En `animated_html`, las especificaciones locales de Simple y eficaz y Cómic cálido animan los turnos, el acercamiento del abrazo y el cambio de manos de una sola pieza. Para SVG propio define las pistas. En un plano con dos personajes, consulta `interaction_guide` en `get_illustration_tasks`. Para una especificación usa `facing`, `conversation`, `embrace` o `handoff` según la acción. En SVG revisa la dirección de la mirada, la conexión entre brazo y mano y el contacto de ambas palmas con el mismo objeto.

Si es una continuación, usa `cast_from_project` en `create_project` con el proyecto que haya elegido la persona. Consulta `visual_cast` en `get_illustration_tasks` antes de definir las figuras. Conserva los nombres, el tono de piel, el vello facial y la prenda de cada ficha. Si hay piezas útiles en `cast_assets`, copia solo las necesarias con `define_art_assets` y `from_cast` antes de dibujar. No combines ese argumento con `svg`. Usa `list_art_assets` para comprobar los ids del destino. Al guardar comprueba los avisos `vision_*` de la captura y revisa visualmente cualquier discrepancia antes de cambiar el dibujo.

Para un paisaje de catálogo, consulta `get_illustration_tasks.background_guide`. Puedes enviar el primer plano sobre transparencia y pedir en `submit_scene_art` un `assisted_background` como `{"place":"bosque","contacts":[{"x":50,"y":80,"width":22}]}`. El centro del apoyo y su ancho se expresan en porcentajes enteros del lienzo. Omite los contactos en saltos, agua o si se mueven los pies o la cámara. Conserva los gestos y los objetos de la historia. Revisa el PNG antes de continuar. Si necesitas un lugar preciso o ya dibujaste el fondo, omite la ayuda.

Consulta el esquema de `submit_scene_art` y prueba con `dry_run=true` antes de guardar. Para un plano complejo usa `visual_tier=cinematic` desde la creación del proyecto. Declara en `motion.rig` los actores, contactos, brazos, ojos, capas y estados de continuidad que correspondan al dibujo. Usa identificadores estables entre planos. Si el personaje suelta un objeto, limita el contacto al intervalo de agarre.

Al guardar pide `review_motion=true`. Comprueba las miniaturas, las distancias y los avisos. Corrige o justifica en el plan `art_size_changed`, `art_piece_deformed` y `art_face_covered` (no bloquean ni cambian tu dibujo). Si falla la revisión tras guardar, consulta la revisión actual antes de reintentar. Antes de ensamblar consulta `list_scenes` con `audit=true`. Revisa los cortes con `continuity_warnings`, los planos con `motion_warnings` y los pendientes en `unverified_motion`. Inspecciona también el resultado final con subtítulos y marca si están activos.

- En los gestos esenciales usa `actors[].verify` con `part`, `interval` y `test` (`blink`, `move`, `hold` o `pose`). Verifica cada pie contra el suelo con `contacts[].kind=support` durante su apoyo. Si la mano suelta un objeto, declara su nuevo soporte. La reacción de la otra persona necesita su propia comprobación.
- Antes de repetir un diseño prueba una toma de material y otra de rostro. Usa `get_scene_preview` con `compare_detail=true` para comparar los mismos instantes sin rótulos. Ante un salto de continuidad usa `cut_before=true` por separado. Para giros de perfil prepara varias vistas en `motion.rig.poses`.
- Para importar un PNG propio del estilo usa `generate_art_asset` con `kind=reference` y `reference_id`. Revisa la resolución resultante. Tras actualizar una pieza consulta `asset_changes` en la auditoría y recompón solo las tomas afectadas con `submit_scene_art`, `refresh_assets=true` y la versión actual en `expected_version`. Conserva las copias incrustadas si falta la fuente.
- En todos los estilos termina cada brazo en una sola bolita (circle en la muñeca), sin dedos ni manos detalladas. Separa los fondos y la vegetación detrás del reparto, deja libres caras y cuerpos y usa ids distintos para piezas e instancias. Comprueba los fotogramas inicial, medio y final antes de ensamblar. Si la mano gira con un objeto, define `arms[].grip.xy` en coordenadas de la mano y `angle` en grados. Activa `follow_rotation` cuando corresponda. Verifica tanto el agarre como la muñeca. Para probar un material antes de guardarlo usa `generate_art_asset` con `preview_only=true` y comprueba la resolución y la transparencia. Solo solicita una imagen de referencia si está autorizada para este cliente.
