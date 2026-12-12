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
- Si la persona quiere controlar el resultado, o el video pasa de 2 minutos, muéstrale antes el guion visual (skill `ferimenty-guion-visual`).
- Para **cada** escena: `submit_scene_art` con el dibujo completo y su `motion` (skill `ferimenty-movimiento-2d`). Luego `get_scene_preview`, mira la imagen y repite si se ve chica, vacía, cortada o igual a la anterior.

## 4. Cierre
`assemble_video`, `get_job` hasta terminar, y entrega la ruta del MP4 y qué quedó pendiente. Sé honesto con lo que no pudiste verificar.

## No hagas
- Decidir por la persona lo que debías preguntar.
- Dejar todo con la misma entrada (fundido) en todas las escenas.
- Repetir encuadre, pose o paleta en escenas seguidas.
- Dibujar de memoria personas, personajes u objetos reales sin verificarlos.
- Dibujar rostros improvisados o con luz, lluvia o sombras de borde duro encima (skill `ferimenty-rostros`).
- Gastar el plan de la persona en pruebas que no pidió.
