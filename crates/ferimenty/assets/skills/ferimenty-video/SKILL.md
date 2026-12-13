---
name: ferimenty-video
description: Úsala cuando la persona pida un video, short, reel, cuento animado o explicativo con Ferimenty (la app instalada en su Mac, conectada por MCP). Explica el flujo completo, qué preguntar, cómo escribir el guion, dividirlo en escenas y dibujar cada escena con movimiento real.
---
<!-- ferimenty-skill v1 -->
# Hacer un video con Ferimenty

Ferimenty es una app local que pone la voz (Qwen3-TTS), los subtítulos y el ensamblado. **Tú escribes el guion y dibujas las escenas** con las herramientas del MCP `ferimenty`. Si eres una IA grande, no uses plantillas ni la biblioteca de símbolos: son para modelos pequeños y dejan un resultado plano.

## 1. Empieza preguntando (siempre, una sola vez)
1. Llama a `get_video_options` con la idea de la persona.
2. Hazle **todas** las preguntas de `questions` en **un solo mensaje numerado**, cada una con tu recomendación ya adaptada a su idea: tema, duración, formato, voz, estilo, escenas, subtítulos y quién hace el video (solo tu IA de pago, ambas para ahorrar, o solo la local). Lo que ya dijo no se vuelve a preguntar. Si responde «todo así», usa tus recomendaciones; si dice «decide tú», usa `decisions=delegated_by_user` y cuéntale después qué elegiste.
3. Si el modo usa tu IA, di qué IA eres y pide su visto bueno para que tu proveedor procese el texto del proyecto.
3b. **Referencia visual.** En la pregunta del estilo ofrece: los estilos de Ferimenty, los que la persona guardó (`list_my_styles`; puedes verlos con `get_my_style_image` y aplicarlos con `my_style_id`), uno propio que tú diseñes (`style_description`) o una imagen que suba a este chat: mírala y descríbela en `style_description` (hasta 800 caracteres). Eres libre de crear un estilo nuevo; no estás limitado a los de Ferimenty.
4. `create_project` con `decisions=confirmed_by_user` y `asked` con los ocho ids, y `render_engine=animated_html` para que haya movimiento.

## 1b. Si el tema es real, investiga antes
Si el video trata de personas, personajes de una obra, marcas, lugares, épocas o hechos que existen, **busca primero cómo son de verdad** y arma una ficha visual (skill `ferimenty-hechos-reales`). No dibujes de memoria lo que puedes verificar; si no puedes confirmarlo, dilo y pregunta.

## 2. Guion
- **Si el tema es real, primero los momentos imprescindibles.** Busca los 5 a 10 momentos que todo el mundo reconoce (la pelea del club, la alfombra roja, el giro final), anótalos con su fuente y asegúrate de que el guion los incluye y les da más tiempo (más escenas o más duración). Son los que la persona espera ver (skill `ferimenty-hechos-reales`).- Escríbelo con `write_script` respetando `proposal.script_words`. No lo acortes: un cuento necesita su tiempo.
- Abre con un gancho (skill `ferimenty-gancho-viral`).
- **Revisa tu propio guion** con `review_script` (rúbrica del crítico: gancho, protagonista, conflicto, arco, cierre, desarrollo y ritmo, y al menos dos debilidades concretas). Si no llega al umbral o hay veto, reescribe y vuelve a revisar. Solo entonces se lo muestras a la persona.
- Pide la revisión de la persona **antes** de `approve_script`; el servidor no deja aprobar un guion sin revisar.
- Al aprobar, entrega la **memoria de la historia** con `submit_story_memory` (protagonista, personajes con su aspecto verificado, lugares, objetos que se repiten): sustituye a la extracción automática de un modelo pequeño, que se equivoca.

## 3. Escenas
- `define_beats`: una escena por momento visual (lugar, acción o personaje nuevo), una cada 4 a 6 s. Si la app avisa «pocas escenas», divide más. No juntes dos acciones en una imagen. TÚ decides cuántas ilustraciones necesita cada idea: si una sola basta, una; si la narración cuenta un cambio, un contraste, una secuencia o algo que un dibujo no explica bien, usa dos o más (define_beats conserva las palabras y su orden: cada corte es una ilustración nueva). Elige el punto de corte en la palabra donde de verdad cambia lo que se ve, de modo que cada dibujo dure lo que dura su parte de la narración (el audio real fija cuándo aparece cada uno; evita tomas de menos de 1,5 s). Si las tomas son de una misma idea, conserva encuadre, paleta y personajes para que el cambio se note y márcalo en el plan con `before_after: true` y `different_from_previous`.
- `generate_voice` y espera el job.
- **Planea antes de dibujar** (skill `ferimenty-direccion-visual`): con `plan_scene_visuals` (y después `plan_scene_motion` con el motor animado: qué se mueve, cómo y por qué) escribe, para TODAS las escenas, qué se debe VER, el lugar, el plano, quién actúa (con cuerpo, skill `ferimenty-cuerpos`) y qué se mueve. El servidor revisa la variedad y `submit_scene_art` no funciona hasta que el plan está completo. Así el video muestra la historia en lugar de repetir la misma imagen con subtítulos.
- Si la persona quiere controlar el resultado, o el video pasa de 2 minutos, muéstrale ese plan (skill `ferimenty-guion-visual`) antes de dibujar.
- **La calidad va primero; el ahorro sale de no repetir lo que ya hiciste** (cada escena que escribes y cada imagen que miras se gasta de la suscripción de la persona, pero un video con escenas pobres no sirve aunque cueste poco):
  1. **Define una sola vez lo que se repite** (sale de tu plan: personajes de cuerpo completo y un fondo por lugar) con `define_art_assets`: cada personaje con sus expresiones (`ana-neutral`, `ana-sorpresa`), los fondos y los objetos recurrentes. Hazlo antes de la primera escena, con todo lo que ya sabes que usarás.
  2. **Cada escena compone con esas piezas y dibuja lo propio con todo el detalle que necesite**: `submit_scene_art` con `<use href="#ana-neutral" x=… y=…/>`, el fondo y la luz de ese lugar, los objetos y gestos de esa acción, y su `motion` (skill `ferimenty-movimiento-2d`). Lo que se repite va en piezas; lo que cuenta la escena se dibuja completo.
  3. **Acierta a la primera, y corrige lo que se vea mal.** Una mano suelta, dos personajes encimados, una cara deforme o una escena amontonada se reenvían; los detalles de gusto no.
  4. **Revisa todo de una vez** con `get_contact_sheet` (una sola imagen con todas las escenas, hasta 24 por hoja) y corrige solo lo que de verdad lo necesite. Evita una vista previa por escena; si necesitas ver una de cerca, `get_scene_preview` con `max_px` bajo (512).

## 4. Cierre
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
