# El mismo video en dos idiomas

Una **versión por idioma** es un proyecto vinculado al original que **reutiliza sus imágenes** y rehace lo que depende
del idioma. Se pide al crear el proyecto («También en inglés» / «También en español»), con el botón «Crear la versión en…»
del Resultado, o con `create_language_variant` por MCP.

## Qué se comparte y qué se rehace
- **Se comparte:** las escenas y sus PNG (enlaces duros: no duplican disco), los personajes y los ajustes de estilo.
- **Se rehace:** el guion, con una **traducción adaptada** (frases para decirse en voz alta, mismo tono y hechos, largo ±15 %),
  la voz (una de calidad alta del idioma nuevo), los subtítulos y los rótulos de pantalla (`title` y `chip`). Una escena
  cuyo rótulo cambia se vuelve a capturar; las demás conservan su imagen.
- **No se traduce:** las capas de arte dibujadas por la IA de pago (no llevan texto) ni los nombres propios.
- **Límite conocido:** las voces por personaje se reemplazan por la voz de narrador del idioma nuevo.

## Quién traduce
- **IA de pago (MCP):** manda `translations` (una entrada por escena, mismo orden y mismos id). Mejor calidad.
- **Modelo local:** sin `translations`. Tarda más que una petición, así que responde `estado: traduciendo` y sigue en segundo
  plano; el estado queda en `variantes.json` del proyecto original (`traduciendo`, `listo` o `error`).
- **Automático:** con «También en…» marcado y el proyecto en modo solo IA local, la versión se crea sola al terminar de
  ensamblar el original. Con IA de pago la crea la IA. Una versión nunca pide más versiones.

## Validaciones
Mismas escenas y mismos id; sin textos vacíos; si el texto «traducido» sigue claramente en el idioma de origen se rechaza
(`translation_invalid`). Piden imágenes completas (`images_missing`). Pedir dos veces el mismo idioma devuelve la versión
existente. Si algo falla al construirla, no queda un proyecto a medias.

## Cada idioma entrega lo suyo
Cada versión tiene su carpeta de entrega (`Proyecto (EN)`), su video, sus subtítulos y, si se propone, su publicación
(título y hashtags en ese idioma).

## El idioma de la voz lo manda el texto
`qwen.rs` detecta el idioma del texto (`logic::lang`) y, si contradice el ajuste del proyecto, gana el texto: el idioma que
recibe el motor y la normalización de cifras siguen al texto. Antes un guion en inglés dentro de un proyecto marcado `es`
se leía con reglas del español («104», «GPT-5.6»). Para inglés hay normalización propia (`logic::tts_text_en`).

## API
`GET /api/proyectos/{id}/variantes` y `POST /api/proyectos/{id}/variantes` `{language, translations?, start?}`;
MCP: `get_language_variants`, `create_language_variant`, y `create_project.also_languages`.
