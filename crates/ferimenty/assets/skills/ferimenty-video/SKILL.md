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
- Escríbelo con `write_script` respetando `proposal.script_words`. No lo acortes: un cuento necesita su tiempo.
- Abre con un gancho (skill `ferimenty-gancho-viral`).
- Pide la revisión de la persona **antes** de `approve_script`.

## 3. Escenas
- `define_beats`: una escena por momento visual (lugar, acción o personaje nuevo), una cada 4 a 6 s. Si la app avisa «pocas escenas», divide más. No juntes dos acciones en una imagen.
- `generate_voice` y espera el job.
- **Planea antes de dibujar** (skill `ferimenty-direccion-visual`): con `plan_scene_visuals` escribe, para TODAS las escenas, qué se debe VER, el lugar, el plano, quién actúa (con cuerpo, skill `ferimenty-cuerpos`) y qué se mueve. El servidor revisa la variedad y `submit_scene_art` no funciona hasta que el plan está completo. Así el video muestra la historia en lugar de repetir la misma imagen con subtítulos.
- Si la persona quiere controlar el resultado, o el video pasa de 2 minutos, muéstrale ese plan (skill `ferimenty-guion-visual`) antes de dibujar.
- **Cuida el uso del plan de la persona** (cada escena que escribes y cada imagen que miras se gasta de su suscripción; de eso depende que con Ferimenty haga muchos más videos que sin él):
  1. **Define una sola vez lo que se repite** (sale de tu plan: personajes de cuerpo completo y un fondo por lugar) con `define_art_assets`: cada personaje con sus expresiones (`ana-neutral`, `ana-sorpresa`), los fondos y los objetos recurrentes. Hazlo antes de la primera escena, con todo lo que ya sabes que usarás.
  2. **Cada escena solo compone**: `submit_scene_art` con `<use href="#ana-neutral" x=… y=…/>`, lo propio de esa escena y su `motion` (skill `ferimenty-movimiento-2d`). Una escena típica pesa 2 a 4 KB, no 20 a 60.
  3. **Acierta a la primera.** No reenvíes una escena por detalles menores.
  4. **Revisa todo de una vez** con `get_contact_sheet` (una sola imagen con todas las escenas, hasta 24 por hoja) y corrige solo lo que de verdad lo necesite. Evita una vista previa por escena; si necesitas ver una de cerca, `get_scene_preview` con `max_px` bajo (512).

## 4. Cierre
`assemble_video`, `get_job` hasta terminar, y entrega la ruta del MP4 y qué quedó pendiente. Sé honesto con lo que no pudiste verificar.

## No hagas
- Decidir por la persona lo que debías preguntar.
- Dejar todo con la misma entrada (fundido) en todas las escenas.
- Repetir encuadre, pose o paleta en escenas seguidas.
- Redibujar en cada escena lo que ya definiste como pieza, o reenviar escenas enteras por detalles pequeños.
- Dibujar sin haber planeado las escenas, o repetir la misma composición (un busto tras un mostrador) en todas.
- Dibujar de memoria personas, personajes u objetos reales sin verificarlos.
- Dibujar rostros improvisados o con luz, lluvia o sombras de borde duro encima (skill `ferimenty-rostros`).
- Gastar el plan de la persona en pruebas que no pidió.
